// コンソール。入力して Enter で実行し、結果を下に積む。Shift+Enter で改行する。
// 実行中の出力は少しずつ出す。↑ ↓ で履歴（途中まで打ってから ↑ を押すと、その文字で始まる行だけ）、Tab で補完。
// かっこと引用符は、閉じる方も入れる（console/pairs.ts）。
// エディタなどからの実行（run）も、ここで順に実行して結果を出す。

import { useImperativeHandle, useLayoutEffect, useRef, useState, type KeyboardEvent, type Ref } from "react";
import { complete, completePath, evaluate, interrupt, type ErrorLocation, type EvalError, type EvalReply, type OutputItem } from "../backend";
import { StreamAssembler } from "./stream";
import { tr, useLang } from "../i18n";
import { completionContext } from "./complete";
import { settings } from "../settings";
import { historyPrefix, pairKey } from "./pairs";

type Entry =
  | { id: number; kind: "input" | "text" | "warning" | "hint"; text: string }
  | { id: number; kind: "error"; error: EvalError; code: string };

export type ConsoleHandle = {
  // code を実行する。echo があれば、入力の代わりにそれを書く
  run: (code: string, echo?: string) => Promise<EvalReply | undefined>;
  focus: () => void;
};

type Props = {
  ref?: Ref<ConsoleHandle>;
  onReply: (reply: EvalReply) => void;
  // エラーの場所を押したとき
  onOpenLocation: (file: string, line: number) => void;
};

const HISTORY_KEY = "modelab.console.history";
const HISTORY_LIMIT = 1000;
const MAX_INPUT_ROWS = 10;
// 出力をため込みすぎないよう、古いものから捨てる
const MAX_ENTRIES = 3000;
const MAX_CANDIDATES = 60;

function loadHistory(): string[] {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(HISTORY_KEY) ?? "[]");
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

function saveHistory(history: string[]) {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(history.slice(-HISTORY_LIMIT)));
  } catch {
    // 保存できなくても、このセッションの履歴は使える
  }
}

// 「inner.m 3 行目（関数 inner）」の形。コンソールの入力なら、複数行のときだけ行を書く
function describeLocation(location: ErrorLocation, multiline: boolean): string | undefined {
  const file = location.file?.split(/[\\/]/).pop();
  const where = file ? tr(`${file} ${location.line} 行目`, `${file} line ${location.line}`) : multiline ? tr(`入力の ${location.line} 行目`, `input line ${location.line}`) : undefined;
  if (!where) return undefined;
  return location.function ? tr(`${where}（関数 ${location.function}）`, `${where} (function ${location.function})`) : where;
}

export function errorText(error: EvalError, code: string): string {
  const lines = [`${tr("エラー", "Error")}: ${error.message}`];
  const multiline = code.includes("\n");
  const where = error.location && describeLocation(error.location, multiline);
  if (where) lines.push(`  ${tr("場所", "At")}: ${where}`);
  for (const caller of error.stack) {
    const at = describeLocation(caller, multiline);
    if (at) lines.push(`  ${tr("呼び出し元", "Called from")}: ${at}`);
  }
  return lines.join("\n") + "\n";
}

function commonPrefix(words: string[]): string {
  return words.reduce((prefix, word) => {
    let i = 0;
    while (i < prefix.length && prefix[i] === word[i]) i++;
    return prefix.slice(0, i);
  });
}

export function Console({ ref, onReply, onOpenLocation }: Props) {
  useLang();
  const [entries, setEntries] = useState<Entry[]>([]);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const history = useRef<string[]>(loadHistory());
  // 履歴をたどっている位置と、たどり始めたときの入力
  const browsing = useRef<{ index: number; prefix: string; draft: string } | null>(null);
  const nextId = useRef(0);
  const logRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  // 実行は 1 つずつ（エディタからの実行が重なったら、前のが終わってから）
  const queue = useRef<Promise<unknown>>(Promise.resolve());

  useLayoutEffect(() => {
    const log = logRef.current;
    if (log) log.scrollTop = log.scrollHeight;
  }, [entries, busy, input]);

  const newId = () => nextId.current++;

  const append = (items: Entry[]) => {
    if (items.length === 0) return;
    setEntries((prev) => {
      const next = [...prev];
      for (const item of items) {
        const last = next[next.length - 1];
        // 続けて届いた同じ種類の出力は 1 つにまとめる（行が多いときの描画を軽くする）
        if (last && item.kind !== "error" && last.kind === item.kind && (item.kind === "text" || item.kind === "warning")) {
          next[next.length - 1] = { ...last, text: last.text + item.text };
        } else {
          next.push(item);
        }
      }
      return next.length > MAX_ENTRIES ? next.slice(next.length - MAX_ENTRIES) : next;
    });
  };

  const appendOutput = (items: OutputItem[]) => {
    const pending: Entry[] = [];
    for (const item of items) {
      if (item.kind === "clear") {
        // clc。それまでの出力をすべて消す
        pending.length = 0;
        setEntries([]);
        continue;
      }
      pending.push({ id: newId(), kind: item.kind, text: item.text });
    }
    append(pending);
  };

  const execute = async (code: string, echo: string): Promise<EvalReply | undefined> => {
    append([{ id: newId(), kind: "input", text: echo }]);
    if (code.trim() === "") return undefined;
    setBusy(true);
    try {
      let resolveDone: (reply: EvalReply) => void = () => {};
      const done = new Promise<EvalReply>((resolve) => (resolveDone = resolve));
      const assembler = new StreamAssembler((event) => {
        if (event.type === "items") {
          appendOutput(event.items);
          return;
        }
        appendOutput(event.reply.output);
        if (event.reply.error) append([{ id: newId(), kind: "error", error: event.reply.error, code }]);
        resolveDone(event.reply);
      });
      const reply = await evaluate(code, (chunk) => assembler.chunk(chunk.seq, chunk.items));
      assembler.done(reply);
      const finished = await done;
      onReply(finished);
      return finished;
    } catch (error) {
      append([{ id: newId(), kind: "text", text: `${tr("内部エラー", "Internal error")}: ${String(error)}\n` }]);
      return undefined;
    } finally {
      setBusy(false);
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  };

  const enqueue = (code: string, echo: string) => {
    const result = queue.current.then(() => execute(code, echo));
    queue.current = result.catch(() => undefined);
    return result;
  };

  useImperativeHandle(ref, () => ({ run: (code, echo) => enqueue(code, echo ?? code), focus: () => inputRef.current?.focus() }));

  const submit = (code: string) => {
    browsing.current = null;
    setInput("");
    if (code.trim() !== "") {
      const h = history.current;
      if (h[h.length - 1] !== code) {
        h.push(code);
        saveHistory(h);
      }
    }
    void enqueue(code, code);
  };

  // 履歴を 1 つたどる。動けなければ undefined
  const step = (direction: -1 | 1, caret: number): string | undefined => {
    const h = history.current;
    const state = browsing.current ?? { index: h.length, prefix: historyPrefix(input, caret), draft: input };
    let i = state.index;
    do i += direction;
    while (i >= 0 && i < h.length && !h[i].startsWith(state.prefix));
    if (i < 0) return undefined;
    if (i >= h.length) {
      browsing.current = null;
      return state.draft;
    }
    browsing.current = { ...state, index: i };
    return h[i];
  };

  // Tab: カーソルの前の名前を補う。コマンドの引数（cd Doc）と文字列の中（load('da）は、ファイル・フォルダの名前を補う（console/complete.ts）。
  // 候補が複数なら、共通の部分まで補って候補を並べる（パスは、最後の / の後ろの名前だけを並べる）
  const completeAtCursor = async (target: HTMLTextAreaElement) => {
    const caret = target.selectionStart;
    const before = input.slice(0, caret);
    const context = completionContext(before);
    if (!context) return;
    const typed = context.kind === "name" ? context.prefix : context.token;
    const candidates = context.kind === "name" ? await complete(context.prefix) : await completePath(context.token, context.dirsOnly);
    if (candidates.length === 0) return;
    const common = candidates.length === 1 ? candidates[0] : commonPrefix(candidates);
    if (common.length > typed.length) {
      const next = before.slice(0, caret - typed.length) + common + input.slice(caret);
      setInput(next);
      const position = caret - typed.length + common.length;
      requestAnimationFrame(() => target.setSelectionRange(position, position));
    }
    if (candidates.length > 1) {
      const dirLength = context.kind === "path" ? typed.search(/[^/\\]*$/) : 0;
      const shown = candidates.slice(0, MAX_CANDIDATES).map((c) => c.slice(dirLength)).join("  ");
      const more = candidates.length > MAX_CANDIDATES ? tr(`  …（ほか ${candidates.length - MAX_CANDIDATES} 個）`, `  … (${candidates.length - MAX_CANDIDATES} more)`) : "";
      append([{ id: newId(), kind: "hint", text: `${shown}${more}\n` }]);
    }
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    // IME の変換中の Enter は、変換の確定に使う
    if (event.nativeEvent.isComposing) return;
    const target = event.currentTarget;
    // 実行中の Ctrl+C は中断（文字を選んでいるときはコピー）
    if (busy && event.key === "c" && event.ctrlKey && target.selectionStart === target.selectionEnd) {
      event.preventDefault();
      void interrupt();
      return;
    }
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      if (!busy) submit(input);
    } else if (event.key === "Tab" && !event.shiftKey) {
      event.preventDefault();
      if (!busy) void completeAtCursor(target);
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      // 複数行の入力では、先頭（末尾）の行にいるときだけ履歴をたどる
      const up = event.key === "ArrowUp";
      if (up && target.value.slice(0, target.selectionStart).includes("\n")) return;
      if (!up && target.value.slice(target.selectionEnd).includes("\n")) return;
      const next = step(up ? -1 : 1, target.selectionStart);
      if (next !== undefined) {
        event.preventDefault();
        setInput(next);
      }
    } else if (event.key === "Escape") {
      browsing.current = null;
      setInput("");
    } else if (!busy && settings().console.auto_close !== false && !event.metaKey && (!event.ctrlKey || event.altKey)) {
      // かっこと引用符の自動ペア（AltGr は Ctrl+Alt として届く）
      const edit = pairKey(target.value, target.selectionStart, target.selectionEnd, event.key);
      if (!edit) return;
      event.preventDefault();
      // execCommand なら、Ctrl+Z で戻せて onChange も呼ばれる
      if (edit.from !== edit.to || edit.insert !== "") {
        target.setSelectionRange(edit.from, edit.to);
        document.execCommand(edit.insert === "" ? "delete" : "insertText", false, edit.insert);
      }
      target.setSelectionRange(edit.start, edit.end);
    }
  };

  // ログの空いたところを押したら入力欄へ（文字を選んでいるときは選んだままにする）
  const focusInput = () => {
    if (!window.getSelection()?.toString()) inputRef.current?.focus();
  };

  const renderError = (error: EvalError, code: string) => {
    const multiline = code.includes("\n");
    const link = (location: ErrorLocation, label: string) => {
      const text = describeLocation(location, multiline);
      if (!text) return null;
      const file = location.file;
      return (
        <span className="ml-error-location">
          {`  ${label}: `}
          {file ? (
            <button type="button" className="ml-link" onClick={() => onOpenLocation(file, location.line)} title={tr("エディタでこの行を開く", "Open this line in the editor")}>
              {text}
            </button>
          ) : (
            text
          )}
          {"\n"}
        </span>
      );
    };
    return (
      <>
        {`${tr("エラー", "Error")}: ${error.message}\n`}
        {error.location && link(error.location, tr("場所", "At"))}
        {error.stack.map((caller, i) => (
          <span key={i}>{link(caller, tr("呼び出し元", "Called from"))}</span>
        ))}
      </>
    );
  };

  return (
    <div className="ml-console">
      <div className="ml-panel-header">
        <span>{tr("コンソール", "Console")}</span>
        {busy && (
          <>
            <span className="ml-busy">{tr("実行中…", "Running…")}</span>
            <button type="button" className="ml-stop" onClick={() => void interrupt()} title={tr("実行中の処理を止める（Ctrl+C）", "Stop the running code (Ctrl+C)")}>
              {tr("停止", "Stop")}
            </button>
          </>
        )}
      </div>
      <div className="ml-console-log" ref={logRef} onMouseUp={focusInput}>
        {entries.map((e) => (
          <pre key={e.id} className={`ml-entry ml-entry--${e.kind}`}>
            {e.kind === "input" && <span className="ml-prompt">{">> "}</span>}
            {e.kind === "error" ? renderError(e.error, e.code) : e.text}
          </pre>
        ))}
        <div className="ml-console-input">
          <span className="ml-prompt">{">>"}</span>
          <textarea
            ref={inputRef}
            value={input}
            rows={Math.min(input.split("\n").length, MAX_INPUT_ROWS)}
            readOnly={busy}
            spellCheck={false}
            autoFocus
            aria-label={tr("コマンド", "Command")}
            onChange={(event) => {
              browsing.current = null;
              setInput(event.target.value);
            }}
            onKeyDown={onKeyDown}
          />
        </div>
      </div>
    </div>
  );
}

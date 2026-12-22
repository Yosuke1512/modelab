// コンソール。入力して Enter で実行し、結果を下に積む。Shift+Enter で改行する。
// ↑ ↓ で履歴をたどる。途中まで打ってから ↑ を押すと、その文字で始まる行だけをたどる。履歴はアプリを閉じても残す。

import { useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import { evaluate, interrupt, type ErrorLocation, type EvalError, type EvalReply, type VarInfo } from "../backend";

type Entry = { id: number; kind: "input" | "text" | "warning" | "error"; text: string };

type Props = {
  // 実行のたびに、ワークスペースの変数を知らせる
  onVariables: (variables: VarInfo[]) => void;
};

const HISTORY_KEY = "modelab.console.history";
const HISTORY_LIMIT = 1000;
const MAX_INPUT_ROWS = 10;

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
  const where = location.file ? `${location.file.split(/[\\/]/).pop()} ${location.line} 行目` : multiline ? `入力の ${location.line} 行目` : undefined;
  if (!where) return undefined;
  return location.function ? `${where}（関数 ${location.function}）` : where;
}

export function errorText(error: EvalError, code: string): string {
  const lines = [`エラー: ${error.message}`];
  const multiline = code.includes("\n");
  const where = error.location && describeLocation(error.location, multiline);
  if (where) lines.push(`  場所: ${where}`);
  for (const caller of error.stack) {
    const at = describeLocation(caller, multiline);
    if (at) lines.push(`  呼び出し元: ${at}`);
  }
  return lines.join("\n") + "\n";
}

export function Console({ onVariables }: Props) {
  const [entries, setEntries] = useState<Entry[]>([]);
  const [input, setInput] = useState("");
  const [busy, setBusy] = useState(false);
  const history = useRef<string[]>(loadHistory());
  // 履歴をたどっている位置と、たどり始めたときの入力
  const browsing = useRef<{ index: number; prefix: string; draft: string } | null>(null);
  const nextId = useRef(0);
  const logRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);

  useLayoutEffect(() => {
    const log = logRef.current;
    if (log) log.scrollTop = log.scrollHeight;
  }, [entries, busy, input]);

  const entry = (kind: Entry["kind"], text: string): Entry => ({ id: nextId.current++, kind, text });

  const replyEntries = (code: string, reply: EvalReply): Entry[] => {
    const items = reply.output.map((o) => entry(o.kind, o.text));
    if (reply.error) items.push(entry("error", errorText(reply.error, code)));
    return items;
  };

  const run = async (code: string) => {
    browsing.current = null;
    setInput("");
    setEntries((prev) => [...prev, entry("input", code)]);
    if (code.trim() === "") return;
    const h = history.current;
    if (h[h.length - 1] !== code) {
      h.push(code);
      saveHistory(h);
    }
    setBusy(true);
    try {
      const reply = await evaluate(code);
      setEntries((prev) => [...(reply.clearConsole ? [] : prev), ...replyEntries(code, reply)]);
      onVariables(reply.variables);
    } catch (error) {
      setEntries((prev) => [...prev, entry("error", `エラー: ${String(error)}\n`)]);
    } finally {
      setBusy(false);
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  };

  // 履歴を 1 つたどる。動けなければ undefined
  const step = (direction: -1 | 1): string | undefined => {
    const h = history.current;
    const state = browsing.current ?? { index: h.length, prefix: input, draft: input };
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
      if (!busy) void run(input);
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      // 複数行の入力では、先頭（末尾）の行にいるときだけ履歴をたどる
      const up = event.key === "ArrowUp";
      if (up && target.value.slice(0, target.selectionStart).includes("\n")) return;
      if (!up && target.value.slice(target.selectionEnd).includes("\n")) return;
      const next = step(up ? -1 : 1);
      if (next !== undefined) {
        event.preventDefault();
        setInput(next);
      }
    } else if (event.key === "Escape") {
      browsing.current = null;
      setInput("");
    }
  };

  // ログの空いたところを押したら入力欄へ（文字を選んでいるときは選んだままにする）
  const focusInput = () => {
    if (!window.getSelection()?.toString()) inputRef.current?.focus();
  };

  return (
    <div className="ml-console">
      <div className="ml-panel-header">
        <span>コンソール</span>
        {busy && (
          <>
            <span className="ml-busy">実行中…</span>
            <button type="button" className="ml-stop" onClick={() => void interrupt()} title="実行中の処理を止める（Ctrl+C）">
              停止
            </button>
          </>
        )}
      </div>
      <div className="ml-console-log" ref={logRef} onMouseUp={focusInput}>
        {entries.map((e) => (
          <pre key={e.id} className={`ml-entry ml-entry--${e.kind}`}>
            {e.kind === "input" && <span className="ml-prompt">{">> "}</span>}
            {e.text}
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
            aria-label="コマンド"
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

// スクリプトと関数のファイルのエディタ。
// Ctrl+S で保存（構文の誤りがあれば行に印を付ける）、F5 で保存して実行、F9 で選んだ範囲を実行、
// Ctrl+Enter でカーソルのあるセクション（%% で区切った範囲）を実行する。
// 外で書き換えられたファイルは、エディタを表示したときやウィンドウに戻ったときに、読み込み直すか聞く。

import { indentSelection, indentWithTab } from "@codemirror/commands";
import { setDiagnostics, type Diagnostic } from "@codemirror/lint";
import { EditorState, Prec } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { useEffect, useImperativeHandle, useRef, useState, type Ref } from "react";
import { baseName, checkSyntax, fileModified, readTextFile, samePath, writeTextFile, type EvalError } from "../backend";
import { editorExtensions, settingsCompartment, settingsExtension } from "./setup";
import { asEvalError, reloadSettings, settings, settingsState, useSettings } from "../settings";
import { registerVimActions, setVimMode, useVimMode, vimCompartment, vimExtension, vimMode, vimNormalMode } from "./vimMode";
import { runCommand, sectionAt } from "./text";
import { tr, useLang } from "../i18n";
import { recoveryWriter } from "../recovery";
import { alertDialog, confirmDialog } from "../common/dialogs";

export type ScriptEditorHandle = {
  save: () => Promise<boolean>;
  run: () => Promise<void>;
  gotoLine: (line: number) => void;
  dirty: () => boolean;
};

type Props = {
  ref?: Ref<ScriptEditorHandle>;
  path: string;
  active: boolean;
  cwd: string;
  onDirtyChange: (dirty: boolean) => void;
  // code を実行する（echo はコンソールに書く入力）
  onRun: (code: string, echo: string) => Promise<unknown>;
  onSaved: () => void;
  // タブを閉じる（Vim の :q）
  onClose: () => void;
  // 復旧用のファイルの鍵（文書の ID）と、異常終了から復旧した中身（あれば、ファイルの中身の代わりに出し、保存していない変更にする）
  recoveryKey: string;
  recovered?: string;
};

function diagnosticsOf(view: EditorView, error: EvalError | null): Diagnostic[] {
  if (!error?.location) return [];
  const doc = view.state.doc;
  const line = doc.line(Math.min(Math.max(error.location.line, 1), doc.lines));
  const from = Math.min(line.from + error.location.column - 1, line.to);
  return [{ from, to: Math.min(from + 1, line.to), severity: "error", message: error.message }];
}

export function ScriptEditor({ ref, path, active, cwd, onDirtyChange, onRun, onSaved, onClose, recoveryKey, recovered }: Props) {
  useLang();
  const vimOn = useVimMode();
  const config = useSettings();
  // 設定ファイル（ホームの .modelab）は TOML。実行はせず、保存したら反映する
  const isSettings = config.path !== undefined && samePath(path, config.path);
  const language = isSettings ? "toml" : "matlab";
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const saved = useRef("");
  const modified = useRef<number | null>(null);
  const shiftJis = useRef(false);
  const [status, setStatus] = useState<string>();
  const [loadError, setLoadError] = useState<string>();
  // コールバックは最新のものを使う（エディタは 1 度だけ作るので）
  const latest = useRef({ path, cwd, onRun, onSaved, onClose, onDirtyChange });
  latest.current = { path, cwd, onRun, onSaved, onClose, onDirtyChange };

  const isDirty = () => view.current !== null && view.current.state.doc.toString() !== saved.current;

  // 保存していない中身を、復旧用のファイルに書く（保存したら消す）
  const recovery = useRef(recoveryWriter(recoveryKey));
  const updateRecovery = () => {
    const v = view.current;
    if (v && isDirty()) recovery.current.schedule(() => ({ kind: "script", path: latest.current.path, title: baseName(latest.current.path), text: v.state.doc.toString() }));
    else recovery.current.discard();
  };

  const save = async (): Promise<boolean> => {
    const v = view.current;
    if (!v) return false;
    const { path } = latest.current;
    if (shiftJis.current && !(await confirmDialog(tr(`${baseName(path)} は Shift_JIS で書かれています。UTF-8 で保存しますか？`, `${baseName(path)} is written in Shift_JIS. Save it as UTF-8?`)))) return false;
    const text = v.state.doc.toString();
    try {
      modified.current = await writeTextFile(path, text);
    } catch (error) {
      await alertDialog(String(error));
      return false;
    }
    saved.current = text;
    shiftJis.current = false;
    latest.current.onDirtyChange(isDirty());
    updateRecovery();
    latest.current.onSaved();
    let error: EvalError | null;
    if (isSettings) {
      await reloadSettings();
      const problem = settingsState().error;
      error = problem ? asEvalError(problem) : null;
    } else error = await checkSyntax(text);
    v.dispatch(setDiagnostics(v.state, diagnosticsOf(v, error)));
    const line = error?.location?.line ?? "?";
    setStatus(error ? tr(`構文の誤り: ${line} 行目 ${error.message}`, `Syntax error: line ${line}: ${error.message}`) : isSettings ? tr("保存して、設定を反映しました", "Saved and applied the settings") : tr("保存しました", "Saved"));
    return true;
  };

  const runFile = async () => {
    if (!(await save()) || isSettings) return;
    const command = runCommand(latest.current.path, latest.current.cwd, samePath);
    await latest.current.onRun(command, command);
  };

  const runSelection = () => {
    const v = view.current;
    if (!v || isSettings) return;
    const { from, to } = v.state.selection.main;
    // 選んでいなければ、カーソルのある行
    const code = from === to ? v.state.doc.lineAt(from).text : v.state.sliceDoc(from, to);
    void latest.current.onRun(code, code);
  };

  const runSection = () => {
    const v = view.current;
    if (!v || isSettings) return;
    const lines = v.state.doc.toString().split("\n");
    const cursorLine = v.state.doc.lineAt(v.state.selection.main.head).number - 1;
    const { start, end, title } = sectionAt(lines, cursorLine);
    const code = lines.slice(start, end + 1).join("\n");
    void latest.current.onRun(code, tr(`% セクションを実行: ${title || `${start + 1}〜${end + 1} 行目`}`, `% Run section: ${title || `lines ${start + 1}–${end + 1}`}`));
  };

  const gotoLine = (line: number) => {
    const v = view.current;
    if (!v) return;
    const target = v.state.doc.line(Math.min(Math.max(line, 1), v.state.doc.lines));
    v.dispatch({ selection: { anchor: target.from }, effects: EditorView.scrollIntoView(target.from, { y: "center" }) });
    v.focus();
  };

  useImperativeHandle(ref, () => ({ save, run: runFile, gotoLine, dirty: isDirty }));

  // エディタを作り、ファイルを読む
  useEffect(() => {
    let disposed = false;
    void readTextFile(path)
      .then((file) => {
        if (disposed || !host.current) return;
        saved.current = file.text;
        modified.current = file.modified;
        shiftJis.current = file.encoding === "shiftJis";
        if (shiftJis.current) setStatus(tr("Shift_JIS のファイルとして読みました。保存するときは UTF-8 にします。", "Read as a Shift_JIS file. It will be saved as UTF-8."));
        const keys = Prec.high(
          keymap.of([
            { key: "Mod-s", run: () => (void save(), true), preventDefault: true },
            { key: "F5", run: () => (void runFile(), true), preventDefault: true },
            { key: "F9", run: () => (runSelection(), true), preventDefault: true },
            { key: "Mod-Enter", run: () => (runSection(), true), preventDefault: true },
            { key: "Mod-i", run: indentSelection, preventDefault: true },
          ]),
        );
        view.current = new EditorView({
          parent: host.current,
          state: EditorState.create({
            doc: recovered ?? file.text,
            extensions: [
              // Vim のキーは、ほかのキーの割り当てより先に見る
              vimCompartment.of(vimExtension(vimMode())),
              keys,
              settingsCompartment.of(settingsExtension(settings(), language)),
              basicSetup,
              ...editorExtensions(language),
              keymap.of([{ key: "Tab", run: vimNormalMode }, indentWithTab]),
              EditorView.updateListener.of((update) => {
                if (!update.docChanged) return;
                latest.current.onDirtyChange(isDirty());
                updateRecovery();
              }),
            ],
          }),
        });
        registerVimActions(view.current, { save, close: () => latest.current.onClose() });
        // 復旧した中身は、保存していない変更として始める
        if (recovered !== undefined && recovered !== file.text) {
          latest.current.onDirtyChange(true);
          updateRecovery();
        }
      })
      .catch((error) => setLoadError(String(error)));
    return () => {
      disposed = true;
      view.current?.destroy();
      view.current = null;
      // 閉じた（保存していない変更は、閉じる前に確かめている）
      recovery.current.discard();
    };
    // 1 度だけ作る。path が変わるのは、ファイルを移したときだけなので、中身はそのまま保つ（コールバックは latest で最新を使う）
  }, []);

  // 外で書き換えられていないか、表示したときとウィンドウに戻ったときに確かめる
  useEffect(() => {
    if (!active) return;
    const check = async () => {
      const v = view.current;
      if (!v || modified.current === null) return;
      const now = await fileModified(path);
      if (now === null || now === modified.current) return;
      modified.current = now;
      const question = isDirty()
        ? tr(`${baseName(path)} がほかのアプリで変更されました。読み込み直しますか？（エディタの変更は失われます）`, `${baseName(path)} was changed by another app. Reload it? (Changes in the editor will be lost)`)
        : tr(`${baseName(path)} がほかのアプリで変更されました。読み込み直しますか？`, `${baseName(path)} was changed by another app. Reload it?`);
      if (!(await confirmDialog(question))) return;
      const file = await readTextFile(path);
      saved.current = file.text;
      modified.current = file.modified;
      v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: file.text } });
      latest.current.onDirtyChange(false);
    };
    void check();
    window.addEventListener("focus", check);
    return () => window.removeEventListener("focus", check);
  }, [active, path]);

  // Vim のキー操作の切り替え（開いているすべてのエディタに効く）
  useEffect(() => {
    view.current?.dispatch({ effects: vimCompartment.reconfigure(vimExtension(vimOn)) });
  }, [vimOn]);

  // 設定ファイルが変わったら、開いているエディタにも反映する（文字の大きさが変わると、行の高さを測り直す）
  useEffect(() => {
    const v = view.current;
    v?.dispatch({ effects: settingsCompartment.reconfigure(settingsExtension(config.settings, language)) });
    v?.requestMeasure();
  }, [config.settings, language]);

  useEffect(() => {
    // 検索の欄などを押してこのペインに移ったときは、そこから奪わない
    const v = view.current;
    if (active && v && !v.dom.contains(document.activeElement)) v.focus();
  }, [active]);

  return (
    <div className="ml-editor">
      <div className="ml-editor-toolbar">
        <span className="ml-editor-path" title={path}>
          {path}
        </span>
        <button type="button" onClick={() => void save()} title={tr("保存（Ctrl+S）", "Save (Ctrl+S)")}>
          {tr("保存", "Save")}
        </button>
        {!isSettings && (
          <>
            <button type="button" onClick={() => void runFile()} title={tr("保存して実行（F5）", "Save and run (F5)")}>
              {tr("実行", "Run")}
            </button>
            <button type="button" onClick={runSection} title={tr("カーソルのあるセクションを実行（Ctrl+Enter）", "Run the section at the cursor (Ctrl+Enter)")}>
              {tr("セクションを実行", "Run section")}
            </button>
          </>
        )}
        <button
          type="button"
          className="ml-vim-toggle"
          aria-pressed={vimOn}
          onClick={() => {
            setVimMode(!vimOn);
            view.current?.focus();
          }}
          title={vimOn ? tr("ふつうのキー操作に戻す", "Switch back to the standard keys") : tr("Vim のキー操作に切り替える（:w で保存、:q で閉じる）", "Switch to Vim keys (:w saves, :q closes)")}
        >
          Vim
        </button>
      </div>
      {loadError ? <p className="ml-empty">{loadError}</p> : <div className="ml-editor-host" ref={host} />}
      {status && <div className="ml-editor-status">{status}</div>}
    </div>
  );
}

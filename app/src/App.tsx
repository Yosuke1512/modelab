// メインウィンドウ。左に現在のフォルダ、中央の上に文書（ブロック線図・スクリプト・行列エディタ）のタブ、
// 中央の下にコンソール、右に変数ブラウザを並べる（MATLAB のデスクトップと同じ並び）。ペインの境はドラッグで動かせる。

import { ReactFlowProvider } from "@xyflow/react";
import { useCallback, useEffect, useRef, useState } from "react";
import { baseName, evaluate, getCwd, setCwd as changeDir, type EvalReply, type VarInfo } from "./backend";
import { Console, type ConsoleHandle } from "./console/Console";
import { sampleDiagram } from "./diagram/core/model/sample";
import { DEFAULT_FILE_NAME } from "./diagram/io/file";
import { ARROW_MARKERS } from "./diagram/render/svg";
import { Editor } from "./diagram/ui/Editor";
import { DocumentArea, type Doc } from "./documents/DocumentArea";
import { ScriptEditor, type ScriptEditorHandle } from "./editor/ScriptEditor";
import { FolderPanel } from "./folder/FolderPanel";
import { Splitter, usePaneSizes } from "./layout/Splitter";
import { MatrixEditor } from "./workspace/MatrixEditor";
import { VariableBrowser } from "./workspace/VariableBrowser";

const DIAGRAM: Doc = { id: "diagram", kind: "diagram", title: "ブロック線図（サンプル）" };

export function App() {
  const [toolbarSlot, setToolbarSlot] = useState<HTMLElement | null>(null);
  const [variables, setVariables] = useState<VarInfo[]>([]);
  const [cwd, setCwd] = useState("");
  // 実行のたびに増やす（行列エディタと現在のフォルダを読み直す合図）
  const [version, setVersion] = useState(0);
  const [docs, setDocs] = useState<Doc[]>([DIAGRAM]);
  const [activeId, setActiveId] = useState(DIAGRAM.id);
  const [dirty, setDirty] = useState<ReadonlySet<string>>(new Set());
  const consoleRef = useRef<ConsoleHandle>(null);
  const editors = useRef(new Map<string, ScriptEditorHandle>());
  // 開いたばかりのエディタで、読み終わってから移る行
  const pendingLine = useRef(new Map<string, number>());
  const { sizes, resize } = usePaneSizes();
  const dragStart = useRef(sizes);

  useEffect(() => {
    void getCwd().then(setCwd);
  }, []);

  const onReply = useCallback((reply: EvalReply) => {
    setVariables(reply.variables);
    setCwd(reply.cwd);
    setVersion((v) => v + 1);
  }, []);

  const run = useCallback((code: string, echo?: string) => consoleRef.current?.run(code, echo) ?? Promise.resolve(undefined), []);

  // 黙って実行する（行列エディタでの値の変更）。エラーがあれば、その文を返す
  const runSilently = useCallback(
    async (code: string) => {
      const reply = await evaluate(code);
      onReply(reply);
      return reply.error?.message;
    },
    [onReply],
  );

  const setDocDirty = useCallback((id: string, isDirty: boolean) => {
    setDirty((prev) => {
      if (prev.has(id) === isDirty) return prev;
      const next = new Set(prev);
      if (isDirty) next.add(id);
      else next.delete(id);
      return next;
    });
  }, []);

  const openScript = useCallback((path: string, line?: number) => {
    const id = `script:${path}`;
    setDocs((prev) => (prev.some((d) => d.id === id) ? prev : [...prev, { id, kind: "script", path, title: baseName(path) }]));
    setActiveId(id);
    if (line === undefined) return;
    const editor = editors.current.get(id);
    if (editor) requestAnimationFrame(() => editor.gotoLine(line));
    else pendingLine.current.set(id, line);
  }, []);

  const openMatrix = useCallback((name: string) => {
    const id = `matrix:${name}`;
    setDocs((prev) => (prev.some((d) => d.id === id) ? prev : [...prev, { id, kind: "matrix", name, title: name }]));
    setActiveId(id);
  }, []);

  const closeDoc = (id: string) => {
    const doc = docs.find((d) => d.id === id);
    if (!doc || doc.kind === "diagram") return;
    if (dirty.has(id) && !window.confirm(`${doc.title} に保存していない変更があります。保存せずに閉じますか？`)) return;
    const index = docs.findIndex((d) => d.id === id);
    const next = docs.filter((d) => d.id !== id);
    setDocs(next);
    setDocDirty(id, false);
    editors.current.delete(id);
    if (activeId === id) setActiveId(next[Math.max(0, index - 1)].id);
  };

  const onChangeDir = async (path: string) => {
    try {
      setCwd(await changeDir(path));
    } catch (error) {
      window.alert(String(error));
    }
  };

  // 保存していない変更があれば、ウィンドウを閉じる前に確かめる
  useEffect(() => {
    const warn = (event: BeforeUnloadEvent) => {
      if (dirty.size > 0) event.preventDefault();
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [dirty]);

  const renderDoc = (doc: Doc, active: boolean) => {
    switch (doc.kind) {
      case "diagram":
        return (
          <div className="lc-panes">
            <ReactFlowProvider>
              <Editor initialDiagram={sampleDiagram} initialFile={{ name: DEFAULT_FILE_NAME }} active={active} toolbarSlot={toolbarSlot} variablesSlot={null} />
            </ReactFlowProvider>
          </div>
        );
      case "script":
        return (
          <ScriptEditor
            ref={(handle) => {
              if (!handle) return;
              editors.current.set(doc.id, handle);
              const line = pendingLine.current.get(doc.id);
              if (line !== undefined) {
                pendingLine.current.delete(doc.id);
                // ファイルを読み終わってから移る
                setTimeout(() => handle.gotoLine(line), 150);
              }
            }}
            path={doc.path}
            active={active}
            cwd={cwd}
            onDirtyChange={(isDirty) => setDocDirty(doc.id, isDirty)}
            onRun={run}
            onSaved={() => setVersion((v) => v + 1)}
          />
        );
      case "matrix":
        return <MatrixEditor name={doc.name} active={active} version={version} onEval={runSilently} />;
    }
  };

  return (
    <div className="lc-app">
      <header className="lc-header">
        <span className="ml-brand">modelab</span>
        <div className="lc-header-slot" ref={setToolbarSlot} />
      </header>
      {/* 信号線の矢印の定義だけを置く、見えない SVG */}
      <svg className="lc-defs" aria-hidden="true" dangerouslySetInnerHTML={{ __html: `<defs>${ARROW_MARKERS}</defs>` }} />
      <div className="ml-body">
        <aside className="ml-folder" style={{ width: sizes.folder }} aria-label="現在のフォルダ">
          <FolderPanel
            cwd={cwd}
            refreshToken={version}
            onChangeDir={(path) => void onChangeDir(path)}
            onOpenFile={(path) => openScript(path)}
            onRun={(code) => void run(code)}
          />
        </aside>
        <Splitter axis="x" label="現在のフォルダの幅" onStart={() => (dragStart.current = sizes)} onDrag={(d) => resize("folder", dragStart.current.folder + d)} />
        <main className="ml-center">
          <section className="ml-documents" aria-label="文書">
            <DocumentArea docs={docs} activeId={activeId} dirty={dirty} onSelect={setActiveId} onClose={closeDoc} render={renderDoc} />
          </section>
          <Splitter axis="y" label="コンソールの高さ" onStart={() => (dragStart.current = sizes)} onDrag={(d) => resize("console", dragStart.current.console - d)} />
          <section className="ml-console-area" style={{ height: sizes.console }} aria-label="コンソール">
            <Console ref={consoleRef} onReply={onReply} onOpenLocation={(file, line) => openScript(file, line)} />
          </section>
        </main>
        <Splitter axis="x" label="ワークスペースの幅" onStart={() => (dragStart.current = sizes)} onDrag={(d) => resize("workspace", dragStart.current.workspace - d)} />
        <aside className="ml-side" style={{ width: sizes.workspace }} aria-label="ワークスペース">
          <VariableBrowser variables={variables} onOpen={openMatrix} onRun={(code) => void run(code)} />
        </aside>
      </div>
    </div>
  );
}

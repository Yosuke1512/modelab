// メインウィンドウ。左に現在のフォルダ、中央の上に文書（ブロック線図・スクリプト・行列エディタ）のタブ、
// 中央の下にコンソール、右に変数ブラウザを並べる（MATLAB のデスクトップと同じ並び）。ペインの境はドラッグで動かせる。

import { emit, listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { baseName, createFile, dirName, evaluate, getCwd, openSamples as copySamples, setCwd as changeDir, setLanguage, takeStartupFiles, writeTextFile, type EvalReply, type VarInfo } from "./backend";
import { Console, type ConsoleHandle } from "./console/Console";
import { serializeDiagram } from "./diagram/core/model/serialize";
import { DEFAULT_FILE_NAME, isDiagramPath } from "./diagram/io/file";
import { ARROW_MARKERS } from "./diagram/render/svg";
import { DiagramDocument, EMPTY_DIAGRAM } from "./documents/DiagramDocument";
import { DocumentArea, type Doc } from "./documents/DocumentArea";
import { ScriptEditor, type ScriptEditorHandle } from "./editor/ScriptEditor";
import { FolderPanel } from "./folder/FolderPanel";
import { isLang, setLang, tr, useLang, type Lang } from "./i18n";
import { Splitter, usePaneSizes } from "./layout/Splitter";
import { MatrixEditor } from "./workspace/MatrixEditor";
import { VariableBrowser } from "./workspace/VariableBrowser";

// 変数の名前として使える文字の並び（loop-canvas の文字パラメータをワークスペースに入れるとき）
const IDENTIFIER = /^[A-Za-z][A-Za-z0-9_]*$/;

export function App() {
  const [variables, setVariables] = useState<VarInfo[]>([]);
  const [cwd, setCwd] = useState("");
  // 実行のたびに増やす（行列エディタと現在のフォルダを読み直す合図）
  const [version, setVersion] = useState(0);
  const [docs, setDocs] = useState<Doc[]>([]);
  const [activeId, setActiveId] = useState("");
  // 新しい図の文書の番号
  const nextDiagram = useRef(1);
  // 開いている文書（コールバックの中で、今の一覧を見るため）
  const docsRef = useRef(docs);
  docsRef.current = docs;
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

  // 表示の言語を切り替える。Rust の側（エラー・警告・help）に伝えてから画面を描き直し、図のウィンドウにも伝える
  // （起動したときは main.tsx で伝える）
  const lang = useLang();
  const changeLang = (next: Lang) => {
    void setLanguage(next).finally(() => {
      setLang(next);
      void emit("language-changed", next);
    });
  };

  // open・edit で頼まれたファイルを開く（openFile はこの後で作るので、ref で呼ぶ）
  const openFileRef = useRef<(path: string) => void>(() => {});
  const onReply = useCallback((reply: EvalReply) => {
    setVariables(reply.variables);
    setCwd(reply.cwd);
    setVersion((v) => v + 1);
    for (const path of reply.open) openFileRef.current(path);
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

  // 図を開く。path がなければ新しい図。同じファイルの図がもう開いていれば、そのタブに移る
  const openDiagram = useCallback((path?: string) => {
    const open = path && docsRef.current.find((d) => d.kind === "diagram" && (d.path === path || d.source === path));
    if (open) {
      setActiveId(open.id);
      return;
    }
    const id = `diagram:${nextDiagram.current++}`;
    const doc: Doc = path ? { id, kind: "diagram", source: path, path, title: baseName(path) } : { id, kind: "diagram", title: DEFAULT_FILE_NAME };
    setDocs((prev) => [...prev, doc]);
    setActiveId(id);
  }, []);

  // ファイルを種類に合わせて開く（図は図のエディタ、ほかはスクリプトのエディタ）
  const openFile = useCallback((path: string, line?: number) => (isDiagramPath(path) ? openDiagram(path) : openScript(path, line)), [openDiagram, openScript]);
  openFileRef.current = openFile;

  // エクスプローラーで .mld・.m をダブルクリックして渡されたファイルを開く。起動したときの引数と、
  // 起動しているときにもう一度開いたもの（Windows では 2 つ目のアプリを起動せず、こちらに渡す）。
  // 起動したときは、現在のフォルダを最初のファイルのフォルダにする（図の変数を作るスクリプトなどを、すぐに実行できるように）
  useEffect(() => {
    void takeStartupFiles().then(async (paths) => {
      if (paths.length === 0) return;
      try {
        setCwd(await changeDir(dirName(paths[0])));
      } catch {
        // フォルダに移れなくても、ファイルは開く
      }
      paths.forEach((path) => openFileRef.current(path));
    });
    const unlisten = listen<string[]>("open-files", (event) => event.payload.forEach((path) => openFileRef.current(path)));
    return () => void unlisten.then((off) => off());
  }, []);

  // 現在のフォルダに、空の図のファイルを作って開く
  const createDiagram = useCallback(
    async (path: string) => {
      await createFile(path);
      await writeTextFile(path, serializeDiagram(EMPTY_DIAGRAM));
      setVersion((v) => v + 1);
      openDiagram(path);
    },
    [openDiagram],
  );

  // 図を保存した先が変わったら、タブの名前と、開いているファイルの覚えを変える
  // （エディタは描画のたびに知らせてくるので、変わったときだけ状態を変える）
  const setDiagramFile = useCallback((id: string, name: string, path?: string) => {
    const doc = docsRef.current.find((d) => d.id === id);
    if (doc?.kind !== "diagram" || (doc.title === name && doc.path === path)) return;
    setDocs((prev) => prev.map((d) => (d.id === id && d.kind === "diagram" ? { ...d, title: name, path } : d)));
    if (path !== doc.path) setVersion((v) => v + 1);
  }, []);

  // loop-canvas の図の文字パラメータの値を、ワークスペースの変数にするか聞く
  const offerParameters = useCallback(
    (values: Record<string, number>) => {
      const entries = Object.entries(values).filter(([name]) => IDENTIFIER.test(name));
      if (entries.length === 0) return;
      const list = entries.map(([name, value]) => `${name} = ${value}`).join(tr("、", ", "));
      const question = tr(
        `この図（loop-canvas の図）には、文字パラメータの値があります（${list}）。ワークスペースの変数にしますか？`,
        `This diagram (a loop-canvas diagram) has values for its parameters (${list}). Make them workspace variables?`,
      );
      if (!window.confirm(question)) return;
      void runSilently(entries.map(([name, value]) => `${name} = ${value};`).join(" "));
    },
    [runSilently],
  );

  const openMatrix = useCallback((name: string) => {
    const id = `matrix:${name}`;
    setDocs((prev) => (prev.some((d) => d.id === id) ? prev : [...prev, { id, kind: "matrix", name, title: name }]));
    setActiveId(id);
  }, []);

  const closeDoc = (id: string) => {
    const doc = docs.find((d) => d.id === id);
    if (!doc) return;
    if (dirty.has(id) && !window.confirm(tr(`${doc.title} に保存していない変更があります。保存せずに閉じますか？`, `${doc.title} has unsaved changes. Close without saving?`))) return;
    const index = docs.findIndex((d) => d.id === id);
    const next = docs.filter((d) => d.id !== id);
    setDocs(next);
    setDocDirty(id, false);
    editors.current.delete(id);
    if (activeId === id) setActiveId(next[Math.max(0, index - 1)]?.id ?? "");
  };

  const onChangeDir = async (path: string) => {
    try {
      setCwd(await changeDir(path));
    } catch (error) {
      window.alert(String(error));
    }
  };

  // 授業のサンプルを、ドキュメントの modelab/samples に写して（もうあるファイルは上書きしない）、そこを現在のフォルダにする
  const openSamples = async () => {
    try {
      setCwd(await changeDir(await copySamples()));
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
          <DiagramDocument
            source={doc.source}
            cwd={cwd}
            active={active}
            onDirtyChange={(isDirty) => setDocDirty(doc.id, isDirty)}
            onFileChange={(file) => setDiagramFile(doc.id, file.name, file.path)}
            onParameters={offerParameters}
            workspaceVersion={version}
            onEval={runSilently}
            onSaved={() => setVersion((v) => v + 1)}
            onOpenDiagram={(path) => {
              setVersion((v) => v + 1);
              openDiagram(path);
            }}
          />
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
        <label className="ml-language">
          <span>{tr("表示の言語", "Language")}</span>
          <select value={lang} onChange={(e) => isLang(e.target.value) && changeLang(e.target.value)}>
            <option value="ja">日本語</option>
            <option value="en">English</option>
          </select>
        </label>
      </header>
      {/* 信号線の矢印の定義だけを置く、見えない SVG */}
      <svg className="lc-defs" aria-hidden="true" dangerouslySetInnerHTML={{ __html: `<defs>${ARROW_MARKERS}</defs>` }} />
      <div className="ml-body">
        <aside className="ml-folder" style={{ width: sizes.folder }} aria-label={tr("現在のフォルダ", "Current folder")}>
          <FolderPanel
            cwd={cwd}
            refreshToken={version}
            onChangeDir={(path) => void onChangeDir(path)}
            onOpenFile={(path) => openFile(path)}
            onCreateDiagram={createDiagram}
            onRun={(code) => void run(code)}
            onOpenSamples={() => void openSamples()}
          />
        </aside>
        <Splitter axis="x" label={tr("現在のフォルダの幅", "Current folder width")} onStart={() => (dragStart.current = sizes)} onDrag={(d) => resize("folder", dragStart.current.folder + d)} />
        <main className="ml-center">
          <section className="ml-documents" aria-label={tr("文書", "Documents")}>
            <DocumentArea docs={docs} activeId={activeId} dirty={dirty} onSelect={setActiveId} onClose={closeDoc} render={renderDoc} onOpenSamples={() => void openSamples()} />
          </section>
          <Splitter axis="y" label={tr("コンソールの高さ", "Console height")} onStart={() => (dragStart.current = sizes)} onDrag={(d) => resize("console", dragStart.current.console - d)} />
          <section className="ml-console-area" style={{ height: sizes.console }} aria-label={tr("コンソール", "Console")}>
            <Console ref={consoleRef} onReply={onReply} onOpenLocation={(file, line) => openScript(file, line)} />
          </section>
        </main>
        <Splitter axis="x" label={tr("ワークスペースの幅", "Workspace width")} onStart={() => (dragStart.current = sizes)} onDrag={(d) => resize("workspace", dragStart.current.workspace - d)} />
        <aside className="ml-side" style={{ width: sizes.workspace }} aria-label={tr("ワークスペース", "Workspace")}>
          <VariableBrowser variables={variables} onOpen={openMatrix} onRun={(code) => void run(code)} />
        </aside>
      </div>
    </div>
  );
}

// メインウィンドウ。左に現在のフォルダと、その下に変数ブラウザ（ワークスペース）、中央の上に文書（ブロック線図・スクリプト・行列エディタ・グラフ）のタブ（ペインに分けられる）、
// 中央の下にコンソールを並べる。ペインの境はドラッグで動かせる。

import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  baseName,
  clearRecovery,
  createFile,
  dirName,
  evaluate,
  getCwd,
  listRecovery,
  joinPath,
  openSamples as copySamples,
  setCwd as changeDir,
  simulateDiagram,
  takeStartupFiles,
  writeTextFile,
  type EvalReply,
  type RecoveryEntry,
  type VarInfo,
} from "./backend";
import { Console, type ConsoleHandle } from "./console/Console";
import { serializeDiagram } from "./diagram/core/model/serialize";
import { DEFAULT_FILE_NAME, isDiagramPath } from "./diagram/io/file";
import { ARROW_MARKERS } from "./diagram/render/svg";
import { DiagramDocument, EMPTY_DIAGRAM } from "./documents/DiagramDocument";
import { DocumentArea, type Doc } from "./documents/DocumentArea";
import { TutorialPane } from "./documents/TutorialPane";
import { ScriptEditor, type ScriptEditorHandle } from "./editor/ScriptEditor";
import { FigurePane } from "./figure/FigurePane";
import { useFigures } from "./figure/figures";
import { FolderPanel } from "./folder/FolderPanel";
import { isLang, tr, useLang } from "./i18n";
import { changeLanguage, reloadSettings, settings, settingsState, startupCommands, useSettings } from "./settings";
import { focusDocument, paneKey, splitKey, tabKey } from "./layout/paneFocus";
import { movedPath } from "./documents/movedPath";
import { CONSOLE, closeTab, emptyLayout, focusPane, moveTab, neighbor, nextTab, openTab, paneForFigure, removePane, setRatio, showTab, splitFocused, splitPane } from "./layout/panes";
import { Splitter, usePaneSizes } from "./layout/Splitter";
import { MatrixEditor } from "./workspace/MatrixEditor";
import { VariableBrowser } from "./workspace/VariableBrowser";
import { alertDialog, confirmDialog } from "./common/dialogs";

// 異常終了から復旧するか、もう聞いたか（起動したときに 1 回だけ聞く。開発中の StrictMode は effect を 2 回動かすので）
let recoveryAsked = false;

// 設定ファイルの [startup] を、もう実行したか（1 回だけ）
let startupDone = false;

// 変数の名前として使える文字の並び（loop-canvas の文字パラメータをワークスペースに入れるとき）
const IDENTIFIER = /^[A-Za-z][A-Za-z0-9_]*$/;

export function App() {
  const [variables, setVariables] = useState<VarInfo[]>([]);
  const [cwd, setCwd] = useState("");
  // 実行のたびに増やす（行列エディタと現在のフォルダを読み直す合図）
  const [version, setVersion] = useState(0);
  const [docs, setDocs] = useState<Doc[]>([]);
  // タブの並びと、ペインの分け方
  const [layout, setLayout] = useState(emptyLayout);
  const layoutRef = useRef(layout);
  layoutRef.current = layout;
  // ペインの番号を、最近使った順に
  const recentPanes = useRef<number[]>([]);
  // 新しい図の文書の番号
  const nextDiagram = useRef(1);
  // 開いている文書（コールバックの中で、今の一覧を見るため）
  const docsRef = useRef(docs);
  docsRef.current = docs;
  const [dirty, setDirty] = useState<ReadonlySet<string>>(new Set());
  // 保存していない変更のある文書（確認の窓を待つ間も、今のものを見るため）
  const dirtyRef = useRef(dirty);
  dirtyRef.current = dirty;
  const consoleRef = useRef<ConsoleHandle>(null);
  const editors = useRef(new Map<string, ScriptEditorHandle>());
  // 開いたばかりのエディタで、読み終わってから移る行
  const pendingLine = useRef(new Map<string, number>());
  const { sizes, resize } = usePaneSizes();
  const dragStart = useRef(sizes);
  // 今の実行で、もう前に出した図
  const raisedFigures = useRef(new Set<number>());

  useEffect(() => {
    void getCwd().then(setCwd);
  }, []);

  const lang = useLang();

  // open・edit で頼まれたファイルを開く（openFile はこの後で作るので、ref で呼ぶ）
  const openFileRef = useRef<(path: string) => void>(() => {});
  // ファイルやフォルダを移したら、開いている文書の保存先を合わせる（元の場所に保存し直さないように）
  const followMoves = useCallback((moves: readonly (readonly [string, string])[]) => {
    if (moves.length === 0) return;
    setDocs((prev) =>
      prev.map((doc) => {
        const path = (doc.kind === "script" || doc.kind === "diagram") && doc.path ? movedPath(doc.path, moves) : undefined;
        if (path === undefined) return doc;
        if (doc.kind === "script") return { ...doc, path, title: baseName(path) };
        return { ...doc, path, title: baseName(path), moved: { path } } as Doc;
      }),
    );
  }, []);
  const onReply = useCallback((reply: EvalReply) => {
    raisedFigures.current.clear();
    setVariables(reply.variables);
    setCwd(reply.cwd);
    setVersion((v) => v + 1);
    followMoves(reply.moved);
    for (const path of reply.open) openFileRef.current(path);
    // exit・quit: ウィンドウの × と同じく、保存していない文書があれば確かめてから閉じる（onCloseRequested）
    if (reply.exit) void getCurrentWindow().close();
  }, [followMoves]);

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

  // 図のシミュレーション。To Workspace の変数が増えるので、ワークスペースと開いている表・図を読み直す
  const simulate = useCallback(async (diagram: string, file: string | null, dir: string) => {
    const { written, variables: next } = await simulateDiagram(diagram, file, dir);
    setVariables(next);
    setVersion((v) => v + 1);
    return written;
  }, []);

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
    // 同じファイルがもう開いていれば、そのタブ。ID は開いたときのパスで、ファイルを移しても変えないので、重ならないようにする
    const open = docsRef.current.find((d) => d.kind === "script" && d.path === path);
    let id = open?.id ?? `script:${path}`;
    while (!open && docsRef.current.some((d) => d.id === id && d.kind === "script" && d.path !== path)) id += "'";
    setDocs((prev) => (prev.some((d) => d.id === id) ? prev : [...prev, { id, kind: "script", path, title: baseName(path) }]));
    setLayout((prev) => openTab(prev, id));
    if (line === undefined) return;
    const editor = editors.current.get(id);
    if (editor) requestAnimationFrame(() => editor.gotoLine(line));
    else pendingLine.current.set(id, line);
  }, []);

  // 設定ファイル（ホームの .modelab）を、スクリプトと同じエディタで開く。誤りがあれば、その行へ
  const { path: settingsPath, error: settingsError, failure: settingsFailure } = useSettings();
  const openSettings = useCallback(async () => {
    // 消されていたら、ひな形を作り直す
    await reloadSettings();
    const { path, error, failure } = settingsState();
    if (path && !failure) openScript(path, error?.line);
    else void alertDialog(failure ?? tr("設定ファイルを開けません。", "Cannot open the settings file."));
  }, [openScript]);
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "," || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      event.preventDefault();
      void openSettings();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [openSettings]);

  // 図を開く。path がなければ新しい図。同じファイルの図がもう開いていれば、そのタブに移る
  const openDiagram = useCallback((path?: string) => {
    const open = path && docsRef.current.find((d) => d.kind === "diagram" && (d.path === path || (d.path === undefined && d.source === path)));
    if (open) {
      setLayout((prev) => openTab(prev, open.id));
      return;
    }
    const id = `diagram:${nextDiagram.current++}`;
    const doc: Doc = path ? { id, kind: "diagram", source: path, path, title: baseName(path) } : { id, kind: "diagram", title: DEFAULT_FILE_NAME };
    setDocs((prev) => [...prev, doc]);
    setLayout((prev) => openTab(prev, id));
  }, []);

  // 異常終了から復旧した文書を開く（保存していない変更として。元のファイルは、保存するまで変えない）
  const restoreDocs = useCallback((entries: RecoveryEntry[]) => {
    const restored: Doc[] = entries.flatMap((entry): Doc[] => {
      if (entry.kind === "script" && entry.path) return [{ id: `script:${entry.path}`, kind: "script", path: entry.path, title: baseName(entry.path), recovered: entry.text }];
      if (entry.kind !== "diagram") return [];
      const id = `diagram:${nextDiagram.current++}`;
      return [entry.path ? { id, kind: "diagram", source: entry.path, path: entry.path, title: entry.title, recovered: entry.text } : { id, kind: "diagram", title: entry.title, recovered: entry.text }];
    });
    // 同じファイルがもう開いていれば（起動したときに渡されたファイルなど）、そちらはそのまま
    const added = restored.filter((doc) => !docsRef.current.some((d) => d.id === doc.id || (doc.kind === "diagram" && d.kind === "diagram" && doc.path !== undefined && d.path === doc.path)));
    setDocs((prev) => [...prev, ...added]);
    setLayout((prev) => added.reduce((l, doc) => openTab(l, doc.id), prev));
  }, []);

  // 前回、保存していない変更が残ったまま終わっていたら（アプリが落ちた・電源が切れた）、復旧するか聞く
  useEffect(() => {
    if (recoveryAsked) return;
    recoveryAsked = true;
    void listRecovery()
      .then(async (entries) => {
        if (entries.length === 0) return;
        const names = entries.map((entry) => `・${entry.title}`).join("\n");
        const restore = await confirmDialog(
          tr(
            `前回、保存していない変更が残ったまま modelab が終わりました。復旧しますか？\n\n${names}\n\n復旧した文書は、保存するまで元のファイルを変えません。「消す」を押すと、この変更は消えます。`,
            `modelab ended last time with unsaved changes. Recover them?\n\n${names}\n\nRecovered documents do not change the original files until you save them. Press Discard to delete these changes.`,
          ),
          { ok: tr("復旧する", "Recover"), cancel: tr("消す", "Discard") },
        );
        // 復旧した文書は、新しい鍵で書き直す
        await clearRecovery();
        if (restore) restoreDocs(entries);
      })
      .catch(() => {});
  }, [restoreDocs]);

  // ファイルを種類に合わせて開く（図は図のエディタ、ほかはスクリプトのエディタ）
  const openFile = useCallback((path: string, line?: number) => (isDiagramPath(path) ? openDiagram(path) : openScript(path, line)), [openDiagram, openScript]);
  openFileRef.current = openFile;

  // エクスプローラーで .mld・.m をダブルクリックして渡されたファイルを開く。起動したときの引数と、
  // 起動しているときにもう一度開いたもの（2 つ目のアプリを起動せず、こちらに渡す）。
  // 起動したときは、現在のフォルダを最初のファイルのフォルダにする（図の変数を作るスクリプトなどを、すぐに実行できるように）
  useEffect(() => {
    void takeStartupFiles().then(async (paths) => {
      // 設定ファイルの [startup]。フォルダと検索パスを決めてからファイルを開き、残りの命令は最後に実行する
      const first = !startupDone;
      startupDone = true;
      const { setup, commands } = startupCommands(settings(), paths.length > 0);
      if (first) {
        for (const command of setup) await run(command);
        for (const command of commands) void run(command);
      }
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
    async (values: Record<string, number>) => {
      const entries = Object.entries(values).filter(([name]) => IDENTIFIER.test(name));
      if (entries.length === 0) return;
      const list = entries.map(([name, value]) => `${name} = ${value}`).join(tr("、", ", "));
      const question = tr(
        `この図（loop-canvas の図）には、文字パラメータの値があります（${list}）。ワークスペースの変数にしますか？`,
        `This diagram (a loop-canvas diagram) has values for its parameters (${list}). Make them workspace variables?`,
      );
      if (!(await confirmDialog(question))) return;
      void runSilently(entries.map(([name, value]) => `${name} = ${value};`).join(" "));
    },
    [runSilently],
  );

  const openMatrix = useCallback((name: string) => {
    const id = `matrix:${name}`;
    setDocs((prev) => (prev.some((d) => d.id === id) ? prev : [...prev, { id, kind: "matrix", name, title: name }]));
    setLayout((prev) => openTab(prev, id));
  }, []);

  const removeDoc = (id: string) => {
    setDocs((prev) => prev.filter((d) => d.id !== id));
    setLayout((prev) => closeTab(prev, id));
  };

  // plot などの図は、描いたときにタブを前に出す。1 回の実行で前に出すのは図ごとに 1 度だけ
  // （drawnow で描き直し続ける間も、ほかのタブを見られるように）。ペインを分けていれば、図のあるペインに出し、キー入力の先は変えない
  const { figures, close: closeFigure } = useFigures({
    onUpdated: (figure) => {
      const id = `figure:${figure}`;
      setDocs((prev) => (prev.some((d) => d.id === id) ? prev : [...prev, { id, kind: "figure", figure, title: `Figure ${figure}` }]));
      if (raisedFigures.current.has(figure)) return;
      raisedFigures.current.add(figure);
      setLayout((prev) => showTab(prev, id, paneForFigure(prev, (tab) => tab.startsWith("figure:"))));
    },
    onClosed: (figure) => removeDoc(`figure:${figure}`),
  });

  const closeDoc = async (id: string) => {
    const doc = docsRef.current.find((d) => d.id === id);
    if (!doc) return;
    if (dirtyRef.current.has(id) && !(await confirmDialog(tr(`${doc.title} に保存していない変更があります。保存せずに閉じますか？`, `${doc.title} has unsaved changes. Close without saving?`)))) return;
    if (doc.kind === "figure") closeFigure(doc.figure);
    removeDoc(id);
    setDocDirty(id, false);
    editors.current.delete(id);
  };

  useEffect(() => {
    recentPanes.current = [layout.focus, ...recentPanes.current.filter((id) => id !== layout.focus)];
  }, [layout.focus]);

  // ペインを使う。描き直してから、中のエディタなどにキー入力の先を移す
  const enterPane = useCallback((pane?: number) => {
    if (pane !== undefined) setLayout((prev) => focusPane(prev, pane));
    requestAnimationFrame(() => focusDocument(document.querySelector(`[data-pane="${layoutRef.current.focus}"]`)));
  }, []);

  // Ctrl+H・J・K・L か Ctrl+矢印キーで、文書のペインとコンソールの間を移る。左の列からは、右で文書に移る。
  // Ctrl+Tab と Ctrl+Shift+Tab で、使っているペインのタブを移る（コンソールからは、移ったタブの文書に入る）。エディタや Vim より先に受ける
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const at = event.target instanceof Element ? event.target : null;
      const step = tabKey(event);
      if (step && !at?.closest("dialog, [role=dialog]")) {
        event.preventDefault();
        event.stopPropagation();
        const tab = nextTab(layoutRef.current, step);
        if (tab) {
          setLayout((prev) => openTab(prev, tab));
          enterPane();
        }
        return;
      }
      // Ctrl+Shift+H・J・K・L か Ctrl+Shift+矢印キーで、使っているペインを分ける（押し続けても 1 度だけ）
      const splitSide = splitKey(event);
      if (splitSide && !at?.closest("dialog, [role=dialog]")) {
        event.preventDefault();
        event.stopPropagation();
        if (event.repeat) return;
        setLayout((prev) => splitFocused(prev, splitSide));
        enterPane();
        return;
      }
      const key = paneKey(event);
      if (!key || at?.closest("dialog, [role=dialog]")) return;
      const { focus } = layoutRef.current;
      const side = at?.closest(".ml-side");
      const target = side ? (key.side === "right" ? focus : undefined) : neighbor(layoutRef.current, at?.closest(".ml-console-area") ? CONSOLE : focus, key.side, recentPanes.current);
      // 移る先がない矢印キーは、単語ごとの移動などに使う
      if (key.arrow && target === undefined) return;
      event.preventDefault();
      event.stopPropagation();
      if (target === CONSOLE) consoleRef.current?.focus();
      else if (target !== undefined) enterPane(target);
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [enterPane]);

  const onChangeDir = async (path: string) => {
    try {
      setCwd(await changeDir(path));
    } catch (error) {
      void alertDialog(String(error));
    }
  };

  // 授業のサンプルを、ドキュメントの modelab/samples に写して（もうあるファイルは上書きしない）、そこを現在のフォルダにする
  const openSamples = async () => {
    try {
      setCwd(await changeDir(await copySamples()));
    } catch (error) {
      void alertDialog(String(error));
    }
  };

  // チュートリアルの中のサンプルの名前を押したら、サンプルを写して、そのファイルを開く
  const openSample = async (name: string) => {
    try {
      const folder = await copySamples();
      setCwd(await changeDir(folder));
      openFile(joinPath(folder, name));
    } catch (error) {
      void alertDialog(String(error));
    }
  };

  const openTutorial = () => {
    const id = "tutorial";
    setDocs((prev) => (prev.some((d) => d.id === id) ? prev : [...prev, { id, kind: "tutorial", title: tr("チュートリアル", "Tutorial") }]));
    setLayout((prev) => openTab(prev, id));
    enterPane();
  };

  // 保存していない変更があれば、メインウィンドウを閉じる前に確かめる（Tauri のウィンドウは beforeunload では止められない）。
  // 閉じたら、Rust の側で復旧用のファイルを消す
  useEffect(() => {
    const unlisten = getCurrentWindow().onCloseRequested(async (event) => {
      const titles = docsRef.current.filter((d) => dirtyRef.current.has(d.id)).map((d) => `・${d.title}`);
      if (titles.length === 0) return;
      const quit = await confirmDialog(
        tr(`保存していない変更があります。保存せずに終了しますか？\n\n${titles.join("\n")}`, `There are unsaved changes. Quit without saving?\n\n${titles.join("\n")}`),
        { ok: tr("保存せずに終了", "Quit without saving"), cancel: tr("キャンセル", "Cancel") },
      );
      if (!quit) event.preventDefault();
    });
    return () => void unlisten.then((off) => off());
  }, []);

  const renderDoc = (doc: Doc, { active, visible }: { active: boolean; visible: boolean }) => {
    switch (doc.kind) {
      case "diagram":
        return (
          <DiagramDocument
            source={doc.source}
            cwd={cwd}
            active={active}
            visible={visible}
            onDirtyChange={(isDirty) => setDocDirty(doc.id, isDirty)}
            onFileChange={(file) => setDiagramFile(doc.id, file.name, file.path)}
            onParameters={offerParameters}
            workspaceVersion={version}
            onEval={runSilently}
            onSimulate={simulate}
            onSaved={() => setVersion((v) => v + 1)}
            moved={doc.moved}
            onOpenDiagram={(path) => {
              setVersion((v) => v + 1);
              openDiagram(path);
            }}
            recoveryKey={doc.id}
            recovered={doc.recovered}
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
            onClose={() => void closeDoc(doc.id)}
            recoveryKey={doc.id}
            recovered={doc.recovered}
          />
        );
      case "figure": {
        const figure = figures.get(doc.figure);
        return figure && <FigurePane figure={figure} />;
      }
      case "matrix":
        return <MatrixEditor name={doc.name} active={active} version={version} onEval={runSilently} />;
      case "tutorial":
        return <TutorialPane onOpenSample={(name) => void openSample(name)} />;
    }
  };

  return (
    <div className="lc-app">
      <header className="lc-header">
        <span className="ml-brand">modelab</span>
        <button
          type="button"
          className="ml-settings-button"
          data-error={settingsError || settingsFailure ? true : undefined}
          onClick={() => void openSettings()}
          title={
            settingsFailure ??
            (settingsError
              ? tr(`${settingsPath} の ${settingsError.line} 行目に誤りがあります: ${settingsError.message}`, `Error at line ${settingsError.line} of ${settingsPath}: ${settingsError.message}`)
              : tr("設定ファイル（.modelab）を開く（Ctrl+,）", "Open the settings file (.modelab) (Ctrl+,)"))
          }
        >
          {settingsError || settingsFailure ? tr("設定に誤りがあります", "Error in settings") : tr("設定", "Settings")}
        </button>
        <button type="button" onClick={openTutorial} title={tr("使い方の手順を、授業のサンプルに沿って読む", "Step-by-step guide with the lesson samples (in Japanese)")}>
          {tr("チュートリアル", "Tutorial")}
        </button>
        <label className="ml-language">
          <span>{tr("表示の言語", "Language")}</span>
          <select value={lang} onChange={(e) => isLang(e.target.value) && void changeLanguage(e.target.value)}>
            <option value="ja">日本語</option>
            <option value="en">English</option>
          </select>
        </label>
      </header>
      {/* 信号線の矢印の定義だけを置く、見えない SVG */}
      <svg className="lc-defs" aria-hidden="true" dangerouslySetInnerHTML={{ __html: `<defs>${ARROW_MARKERS}</defs>` }} />
      <div className="ml-body">
        <aside className="ml-side" style={{ width: sizes.folder }}>
          <section className="ml-folder" aria-label={tr("現在のフォルダ", "Current folder")}>
            <FolderPanel
              cwd={cwd}
              refreshToken={version}
              onChangeDir={(path) => void onChangeDir(path)}
              onOpenFile={(path) => openFile(path)}
              onMoved={(from, to) => {
                followMoves([[from, to]]);
                setVersion((v) => v + 1);
              }}
              onCreateDiagram={createDiagram}
              onRun={(code) => void run(code)}
              onOpenSamples={() => void openSamples()}
            />
          </section>
          <Splitter axis="y" label={tr("ワークスペースの高さ", "Workspace height")} onStart={() => (dragStart.current = sizes)} onDrag={(d) => resize("workspaceHeight", dragStart.current.workspaceHeight - d)} />
          <section className="ml-workspace-area" style={{ height: sizes.workspaceHeight }} aria-label={tr("ワークスペース", "Workspace")}>
            <VariableBrowser variables={variables} onOpen={openMatrix} onRun={(code) => void run(code)} />
          </section>
        </aside>
        <Splitter axis="x" label={tr("左の列の幅", "Left column width")} onStart={() => (dragStart.current = sizes)} onDrag={(d) => resize("folder", dragStart.current.folder + d)} />
        <main className="ml-center">
          <section className="ml-documents" aria-label={tr("文書", "Documents")}>
            <DocumentArea
              docs={docs}
              layout={layout}
              dirty={dirty}
              onSelect={(id) => {
                setLayout((prev) => openTab(prev, id));
                enterPane();
              }}
              onClose={(id) => void closeDoc(id)}
              onFocusPane={(pane) => setLayout((prev) => focusPane(prev, pane))}
              onMove={(id, pane, index) => {
                setLayout((prev) => moveTab(prev, id, pane, index));
                enterPane();
              }}
              onSplit={(pane, side, tab) => {
                setLayout((prev) => splitPane(prev, pane, side, tab));
                enterPane();
              }}
              onClosePane={(pane) => {
                setLayout((prev) => removePane(prev, pane));
                enterPane();
              }}
              onRatio={(split, ratio) => setLayout((prev) => setRatio(prev, split, ratio))}
              render={renderDoc}
              onOpenSamples={() => void openSamples()}
              onOpenTutorial={openTutorial}
            />
          </section>
          <Splitter axis="y" label={tr("コンソールの高さ", "Console height")} onStart={() => (dragStart.current = sizes)} onDrag={(d) => resize("console", dragStart.current.console - d)} />
          <section className="ml-console-area" style={{ height: sizes.console }} aria-label={tr("コンソール", "Console")}>
            <Console ref={consoleRef} onReply={onReply} onOpenLocation={(file, line) => openScript(file, line)} />
          </section>
        </main>
      </div>
    </div>
  );
}

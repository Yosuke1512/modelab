// 1 つの図を編集するペイン（キャンバスと各パネル）。
// ブロックの中身の図をタブで開いているときは、表示している図（active）だけがヘッダに操作ボタンを出し、ショートカットを受け付ける。
// 表示していない図も、図・履歴・表示範囲を保つため、隠すだけで残しておく。
// 応答パネルは、キャンバスの右に並べて出す（右から伸びて出てくる）。
// スマホの画面では、パネルをキャンバスの下に切り替えて出し、応答パネルはペイン全体に重ねる。

import {
  Background,
  ConnectionLineType,
  ControlButton,
  Controls,
  ReactFlow,
  SelectionMode,
  useReactFlow,
} from "@xyflow/react";
import { useEffect, useId, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState, type Ref } from "react";
import { copyFragment, pasteFragment, pasteOffset } from "../core/model/clipboard";
import { baseName as fileNameOf, createFile, dirName, fileModified, interrupt, joinPath, readTextFile, writeTextFile } from "../../backend";
import { syncAllPorts, terminalsOf, type Terminals } from "../core/model/blockPorts";
import { useSidePanel } from "./state/sidePanel";
import { useToolbarTab, type ToolbarTab } from "./state/toolbarTab";
import { SimulationBanner } from "./SimulationBanner";
import { addNode, isSameDiagram, removeElements, updateNode, updateWire } from "../core/model/edit";
import { diagramFileNameInFolder, subsystemFileName, subsystemTemplate } from "../core/model/subsystem";
import { createNode } from "../core/model/factory";
import { parseDiagram, serializeDiagram } from "../core/model/serialize";
import type { TfView } from "../core/derivation";
import type { BlockNode, Diagram, NodeKind, Point } from "../core/model/types";
import { baseName, exportFile, readFile, saveFile, saveFileAs, type DiagramFile } from "../io/file";
import { svgToPng } from "../io/png";
import { diagramToSvg } from "../io/svg";
import { PAPER } from "../render/svg";
import { GRID, snapToGrid } from "./flow/grid";
import { nodeTypes } from "./flow/nodes";
import { useFlowBinding, type Highlight } from "./flow/useFlowBinding";
import { edgeTypes } from "./flow/WireEdge";
import { WireEditingContext, type WireEditing } from "./flow/wireEditing";
import { IconSelect } from "./icons";
import { AnalysisPanel, AnalysisUnavailable } from "./panels/AnalysisPanel";
import { DerivationPanel } from "./panels/DerivationPanel";
import { PropertyPanel } from "./panels/PropertyPanel";
import { Toolbar } from "./panels/Toolbar";
import { useDerivation } from "./state/useDerivation";
import { useClipboardShortcuts } from "./state/useClipboardShortcuts";
import { useDiagramHistory } from "./state/useDiagramHistory";
import { useTouch } from "./state/useMediaQuery";
import { Splitter } from "../../layout/Splitter";
import { useSaveShortcuts } from "./state/useSaveShortcuts";
import { useUndoRedoShortcuts } from "./state/useUndoRedoShortcuts";
import { useUnsavedChangesWarning } from "./state/useUnsavedChangesWarning";
import { tr, useLang } from "../../i18n";
import { recoveryWriter } from "../../recovery";
import { alertDialog, confirmDialog } from "../../common/dialogs";

// 外から、このペインを操作するための窓口。
// apply: 図を編集する（子の図を保存したときに、親の図のブロックの式を更新する）。open: ファイルを開いて、今の図と置き換える
// diagram: いまの図
export type EditorHandle = {
  diagram: Diagram;
  apply: (edit: (diagram: Diagram) => Diagram) => void;
  open: (path: string) => void;
};

type Props = {
  ref?: Ref<EditorHandle>;
  initialDiagram: Diagram;
  // ファイルに保存してある図（initialDiagram と違うとき。違いは未保存の変更になる）
  initialSaved?: Diagram;
  initialFile: DiagramFile;
  // 現在のフォルダ。まだ保存先のない図の、保存のダイアログはここで開く（ファイルは現在のフォルダの一覧から開く）
  folder?: string;
  // ショートカットを受け付けるか（使っているペインの、選んでいるタブか）
  active: boolean;
  // 見えているか（ペインを分けていると、使っていないペインの図も見えている）
  visible: boolean;
  // ブロックの中身の図（子の図）か
  linked?: boolean;
  // 図のファイルを文書のタブで開く（ブロックの中身の図を開くのに使う）
  onOpenDiagram?: (path: string) => void;
  // 親の図: 別のファイルを開く前の確認（false なら開かない）と、開いた後の知らせ
  confirmReplace?: () => boolean;
  onReplaced?: () => void;
  // 開いている・保存先のファイルが変わったときの知らせ
  onFileChange?: (file: DiagramFile) => void;
  // ファイルを移したら、移した先（移すたびに新しいもの）
  moved?: { path: string };
  // 保存した図と、未保存の変更の有無の知らせ
  onSaved?: (diagram: Diagram) => void;
  onDirtyChange?: (dirty: boolean) => void;
  // ワークスペースが変わるたびに増える数（伝達関数の数値の形を求め直す）
  workspaceVersion?: number;
  // 言語の文を黙って実行する（数値の形をワークスペースに書き出す）。エラーがあればその文を返す
  onEval?: (code: string) => Promise<string | undefined>;
  // 図をシミュレーションする（From Workspace → To Workspace）。書き出した変数の名前を返す
  onSimulate?: (diagram: string, file: string | null, dir: string) => Promise<string[]>;
  // 保存していない図を書く、復旧用のファイルの鍵（文書の ID。なければ書かない）
  recoveryKey?: string;
};

// 端子のラベルを、変数の名前に使う形にする（"R(s)" → "R"、"\theta_{ref}" → "theta_ref"）
function labelKey(label: string): string {
  const plain = label.replace(/[\\{}\s]/g, "");
  return plain.replace(/(\(s\)|\(z\)|\(t\)|\[k\])$/, "");
}

const showError = (error: unknown) => void alertDialog(error instanceof Error ? error.message : String(error));

// 図全体を表示するときの余白（パネルはキャンバスの外のサイドバーに出すので、四方とも同じ）
const FIT_VIEW_OPTIONS = { padding: "40px" } as const;

// サイドバー（選択した要素の編集と、伝達関数・応答）の幅
const SIDEBAR_WIDTH = 400;
const SIDEBAR_LIMITS = [300, 900] as const;

type SideTab = "derivation" | "response";

export function Editor({
  ref,
  initialDiagram,
  initialSaved,
  initialFile,
  folder,
  active,
  visible,
  linked = false,
  onOpenDiagram,
  confirmReplace,
  onReplaced,
  onFileChange,
  moved,
  onSaved,
  onDirtyChange,
  workspaceVersion,
  onEval,
  onSimulate,
  recoveryKey,
}: Props) {
  useLang();
  const { diagram, canUndo, canRedo, actions } = useDiagramHistory(initialDiagram);
  const [highlight, setHighlight] = useState<Highlight | null>(null);
  // サイドバーの下で見せるもの（伝達関数か応答）と、サイドバーの幅
  const [sideTab, setSideTab] = useState<SideTab>("derivation");
  const [panelOpen, togglePanel] = useSidePanel();
  const [toolbarTab, selectToolbarTab] = useToolbarTab();
  const [sideWidth, setSideWidth] = useState(SIDEBAR_WIDTH);
  const sideWidthAtDrag = useRef(SIDEBAR_WIDTH);
  const { flowProps, selection, select, measured, routes } = useFlowBinding(diagram, actions, highlight);
  const { screenToFlowPosition, fitView, getViewport, setViewport } = useReactFlow();
  const [connecting, setConnecting] = useState(false);
  const touch = useTouch();
  const fitViewOptions = FIT_VIEW_OPTIONS;
  // 指で操作する端末で、1 本指のドラッグを範囲選択に使うか（使わなければ画面を動かす）
  const [selectMode, setSelectMode] = useState(false);
  // 「上書き保存」の保存先（開いたファイルや、名前を付けて保存で選んだファイル）
  const [file, setFile] = useState<DiagramFile>(initialFile);
  // ファイルを移したら、保存先を合わせる（描画の間に合わせ、古い保存先を onFileChange で知らせない）
  const [seenMove, setSeenMove] = useState(moved);
  if (moved !== seenMove) {
    setSeenMove(moved);
    if (moved) setFile({ name: fileNameOf(moved.path), path: moved.path });
  }
  useEffect(() => onFileChange?.(file), [file, onFileChange]);
  // 中身の図を探す場所（保存していない図は、現在のフォルダ）
  const place = { file: file.path, dir: file.path ? dirName(file.path) : (file.dir ?? folder ?? "") };
  const derivationState = useDerivation(diagram, workspaceVersion, place);

  // 中身の図の端子が変わったら（保存されたとき、この図を開いたとき）、ブロックのポートを合わせる
  const refs = JSON.stringify(diagram.nodes.flatMap((n) => (n.kind === "block" && n.ref ? [[n.id, n.ref]] : [])));
  useEffect(() => {
    const names = [...new Set((JSON.parse(refs) as [string, string][]).map(([, name]) => name))];
    if (!file.path || names.length === 0) return;
    const dir = dirName(file.path);
    let cancelled = false;
    void Promise.all(
      names.map(async (name): Promise<[string, Terminals][]> => {
        try {
          return [[name, terminalsOf(parseDiagram((await readTextFile(joinPath(dir, name))).text))]];
        } catch {
          // 読めない中身の図は、伝達関数のパネルで知らせる。ポートはそのまま
          return [];
        }
      }),
    ).then((children) => {
      if (!cancelled) actions.rewrite((d) => syncAllPorts(d, new Map(children.flat())));
    });
    return () => {
      cancelled = true;
    };
  }, [refs, file.path, workspaceVersion, actions]);

  // シミュレーションで書き出した変数（図を変えたら消す）。seconds はかかった時間。停止ボタンで止めたら、names は空
  const [simulated, setSimulated] = useState<{ diagram: Diagram; names: string[]; seconds: number }>();
  const [simulating, setSimulating] = useState(false);
  const stopRequested = useRef(false);
  const stopSimulation = () => {
    stopRequested.current = true;
    void interrupt();
  };
  const simulate = async () => {
    if (!onSimulate || simulating) return;
    setSimulated(undefined);
    setSimulating(true);
    stopRequested.current = false;
    const start = performance.now();
    const seconds = () => (performance.now() - start) / 1000;
    try {
      const names = await onSimulate(serializeDiagram(diagram), place.file ?? null, place.dir);
      setSimulated({ diagram, names, seconds: seconds() });
    } catch (error) {
      if (stopRequested.current) setSimulated({ diagram, names: [], seconds: seconds() });
      else showError(error);
    } finally {
      setSimulating(false);
    }
  };

  // 最後に開いた・保存した時点の図。編集は新しい図を作るので、要素が同じものかどうかで未保存の変更があるかがわかる
  // （元に戻すで保存した時点に戻れば、変更なしに戻る）
  const [savedDiagram, setSavedDiagram] = useState<Diagram>(initialSaved ?? diagram);
  const dirty = !isSameDiagram(diagram, savedDiagram);
  useUnsavedChangesWarning(dirty);
  useEffect(() => onDirtyChange?.(dirty), [dirty, onDirtyChange]);

  // 保存していない図を、復旧用のファイルに書く（保存したら消す。閉じたら消す）
  const recovery = useMemo(() => (recoveryKey ? recoveryWriter(recoveryKey) : undefined), [recoveryKey]);
  useEffect(() => {
    if (!recovery) return;
    if (dirty) recovery.schedule(() => ({ kind: "diagram", path: file.path ?? null, title: file.name, text: serializeDiagram(diagram) }));
    else recovery.discard();
  }, [recovery, dirty, diagram, file]);
  useEffect(() => () => recovery?.discard(), [recovery]);
  const canvasRef = useRef<HTMLDivElement>(null);

  // ツールバーの段を開け閉めしてキャンバスの上端が動いたら、その分だけ表示範囲をずらし、図を画面の同じ位置に保つ（描かれる前に合わせる）
  const canvasTop = useRef<number>(undefined);
  const pressToolbarTab = (tab: ToolbarTab) => {
    canvasTop.current = canvasRef.current?.getBoundingClientRect().top;
    selectToolbarTab(tab);
  };
  useLayoutEffect(() => {
    const before = canvasTop.current;
    canvasTop.current = undefined;
    const after = canvasRef.current?.getBoundingClientRect().top;
    if (before === undefined || after === undefined || before === after) return;
    const { x, y, zoom } = getViewport();
    void setViewport({ x, y: y + before - after, zoom });
  }, [toolbarTab, getViewport, setViewport]);
  // 図ごとに別の id にする（同じだと、背景の点の模様を別の図のもので描いてしまう）
  const flowId = `lc-flow${useId()}`;
  useUndoRedoShortcuts(actions.undo, actions.redo, active);
  // open は今の図・保存先を見るので、描画のたびに作り直す
  useImperativeHandle(ref, () => ({ diagram, apply: actions.apply, open: (path) => void open(path) }));

  const wireEditing = useMemo<WireEditing>(
    () => ({
      begin: actions.begin,
      end: actions.end,
      setWaypoints: (wireId, waypoints) => actions.apply((d) => updateWire(d, wireId, { waypoints })),
    }),
    [actions],
  );

  // 表示中の範囲の中央に置く。同じ位置にノードがあれば斜めにずらす
  const add = (kind: NodeKind) => {
    const rect = canvasRef.current?.getBoundingClientRect();
    if (!rect) return;
    const center = screenToFlowPosition({ x: rect.left + rect.width / 2, y: rect.top + rect.height / 2 });
    let position: Point = snapToGrid(center);
    while (diagram.nodes.some((node) => node.position.x === position.x && node.position.y === position.y)) {
      position = { x: position.x + 2 * GRID, y: position.y + 2 * GRID };
    }
    const node = createNode(diagram, kind, position);
    actions.apply((d) => addNode(d, node));
    select([node.id]);
  };

  // 切り取りは、コピーしたノード（とつながる信号線）を消す。貼り付けた要素を選んだ状態にする
  useClipboardShortcuts(
    {
      copy: () => copyFragment(diagram, selection.nodes),
      remove: (fragment) => {
        actions.apply((d) => removeElements(d, fragment.nodes.map((node) => node.id), []));
        select([]);
      },
      paste: (fragment) => {
        const rect = canvasRef.current?.getBoundingClientRect();
        if (!rect) return;
        const view = {
          min: screenToFlowPosition({ x: rect.left, y: rect.top }),
          max: screenToFlowPosition({ x: rect.right, y: rect.bottom }),
        };
        const pasted = pasteFragment(diagram, fragment, pasteOffset(diagram, fragment, view, GRID));
        actions.apply(() => pasted.diagram);
        select(pasted.nodeIds);
      },
    },
    active,
  );

  const open = async (path: string) => {
    if (linked || (confirmReplace && !confirmReplace())) return;
    if (dirty && !(await confirmDialog(tr(`${file.name} に保存していない変更があります。保存せずに別の図を開きますか？`, `${file.name} has unsaved changes. Open another diagram without saving?`)))) return;
    try {
      const opened = await readFile(path);
      const loaded = parseDiagram(opened.text);
      actions.apply(() => loaded);
      setFile(opened.file);
      setSavedDiagram(loaded);
      select([]);
      onReplaced?.();
      requestAnimationFrame(() => void fitView(fitViewOptions));
    } catch (error) {
      showError(error);
    }
  };

  // 上書き保存・名前を付けて保存。保存ダイアログを開いている間に編集されても、押した時点の図を保存する
  const saveWith = async (write: typeof saveFile) => {
    const snapshot = diagram;
    try {
      const saved = await write(serializeDiagram(snapshot), file, folder);
      if (!saved) return;
      setFile(saved);
      setSavedDiagram(snapshot);
      onSaved?.(snapshot);
    } catch (error) {
      showError(error);
    }
  };
  const save = () => void saveWith(saveFile);
  const saveAs = () => {
    if (!linked) void saveWith(saveFileAs);
  };
  useSaveShortcuts(save, saveAs, active);

  // 書き出す画像は、初めは図のファイルと同じ場所・名前にする（保存先はダイアログで選ぶ）
  const exportImage = async (format: "svg" | "png") => {
    const name = `${baseName(file.name)}.${format}`;
    try {
      if (format === "svg") {
        await exportFile(diagramToSvg(diagram, measured, routes).svg, name, file, folder);
      } else {
        const png = await svgToPng(diagramToSvg(diagram, measured, routes, { background: PAPER }));
        await exportFile(new Uint8Array(await png.arrayBuffer()), name, file, folder);
      }
    } catch (error) {
      showError(error);
    }
  };

  // ブロックの中身の図を開く。まだなければ、この図と同じフォルダに作って（入力 → 同じ記号・式のブロック → 出力）結び付ける
  const openSubsystem = async (block: BlockNode) => {
    if (!onOpenDiagram) return;
    if (!file.path) {
      showError(tr("中身の図は、この図と同じフォルダに作ります。先にこの図を保存してください", "The inner diagram is created in the folder of this diagram. Save this diagram first"));
      return;
    }
    const dir = dirName(file.path);
    if (block.ref) {
      onOpenDiagram(joinPath(dir, block.ref));
      return;
    }
    const text = window.prompt(tr(`ブロック ${block.symbol} の中身の図のファイル名（この図と同じフォルダ）`, `File name of the inner diagram of block ${block.symbol} (in the folder of this diagram)`), subsystemFileName(block.symbol));
    if (text === null) return;
    const name = diagramFileNameInFolder(text);
    if (!name) {
      showError(tr("同じフォルダのファイル名にしてください（/ や \\ を含まず、. で始まらない名前）", "Use a file name in the same folder (no / or \\, not starting with .)"));
      return;
    }
    const path = joinPath(dir, name);
    try {
      if ((await fileModified(path)) !== null) {
        if (!(await confirmDialog(tr(`${name} はもうあります。この図をブロック ${block.symbol} の中身にしますか？`, `${name} already exists. Use that diagram as the inside of block ${block.symbol}?`)))) return;
      } else {
        await createFile(path);
        await writeTextFile(path, serializeDiagram(subsystemTemplate(block, diagram.ts)));
      }
      actions.apply((d) => updateNode(d, block.id, "block", { ref: name }));
      onOpenDiagram(path);
    } catch (error) {
      showError(error);
    }
  };

  // 数値の形を、伝達関数の変数（初めの名前は T_RY のように、入力と出力のラベルから）にする
  const exportToWorkspace = async (tf: TfView) => {
    const { input, target } = derivationState;
    const suggested = input && target ? `T_${labelKey(input.label)}${labelKey(target.name)}` : "T";
    const name = window.prompt(tr("書き出す変数の名前", "Name of the variable to export"), /^[A-Za-z][A-Za-z0-9_]*$/.test(suggested) ? suggested : "T")?.trim();
    if (!name) return;
    if (!/^[A-Za-z][A-Za-z0-9_]*$/.test(name)) {
      showError(tr(`「${name}」は変数の名前に使えません（英字で始まる英数字と _）`, `"${name}" cannot be a variable name (use letters, digits and _, starting with a letter)`));
      return;
    }
    const list = (values: number[]) => `[${values.map(String).join(", ")}]`;
    const code = `${name} = tf(${list(tf.num)}, ${list(tf.den)}${tf.ts ? `, ${tf.ts}` : ""});`;
    const error = await onEval?.(code);
    if (error) showError(error);
  };

  const propertyPanel = (
    <PropertyPanel diagram={diagram} selection={selection} actions={actions} onOpenSubsystem={onOpenDiagram && ((block) => void openSubsystem(block))} />
  );
  const derivationPanel = (
    <DerivationPanel
      diagram={diagram}
      state={derivationState}
      onHighlight={setHighlight}
      analysisOpen={sideTab === "response"}
      onToggleAnalysis={() => setSideTab((tab) => (tab === "response" ? "derivation" : "response"))}
      onExport={onEval && ((tf) => void exportToWorkspace(tf))}
    />
  );
  // 図を変えて伝達関数を求められなくなっても、応答のタブは閉じずに知らせる
  const { derivation, numeric, ratio, input, target } = derivationState;
  const analysisPanel =
    !derivation?.error && ratio && input && target && onEval ? (
      <AnalysisPanel numeric={numeric} ratio={ratio} inputLabel={input.label} outputLabel={target.name} onEval={onEval} file={file} folder={folder} />
    ) : (
      <AnalysisUnavailable />
    );

  return (
    <section className={visible ? "lc-pane" : "lc-pane lc-pane--hidden"}>
      <Toolbar
        canUndo={canUndo}
        canRedo={canRedo}
        onUndo={actions.undo}
        onRedo={actions.redo}
        onAdd={add}
        linked={linked}
        onSave={save}
        onSaveAs={saveAs}
        onSimulate={onSimulate && (() => void simulate())}
        simulating={simulating}
        simulated={simulated?.diagram === diagram ? simulated : undefined}
        onExport={(format) => void exportImage(format)}
        tab={toolbarTab}
        onSelectTab={pressToolbarTab}
        panelOpen={panelOpen}
        onTogglePanel={() => {
          setHighlight(null);
          togglePanel();
        }}
        ts={diagram.ts}
        onChangeTs={
          linked
            ? undefined
            : (ts) =>
                actions.apply((d) => {
                  const { ts: _, ...rest } = d;
                  return ts === undefined ? rest : { ...rest, ts };
                })
        }
      />
      <div className="lc-pane-body">
        <div ref={canvasRef} className={connecting ? "lc-canvas lc-connecting" : "lc-canvas"}>
          {simulating && <SimulationBanner onStop={stopSimulation} />}
          <WireEditingContext value={wireEditing}>
            <ReactFlow
              {...flowProps}
              id={flowId}
              nodeTypes={nodeTypes}
              edgeTypes={edgeTypes}
              nodeOrigin={[0.5, 0.5]}
              // 中心のグリッド合わせは useFlowBinding で行う。ここでは矢印キーでの移動幅を GRID にするために有効にしておく
              snapToGrid
              snapGrid={[GRID, GRID]}
              connectionLineType={ConnectionLineType.Step}
              connectionRadius={24}
              // 削除のキーは、表示している図だけで受け付ける（隠れている図で選んでいる要素が消えないように）
              deleteKeyCode={active ? ["Backspace", "Delete"] : null}
              // 空いている所の左ドラッグで範囲選択（枠に一部でもかかった要素を選ぶ）。
              // 画面の移動は、スペースキーを押しながらの左ドラッグか、中・右ボタンのドラッグで行う。
              // 指で操作する端末では、1 本指のドラッグで画面を動かし、範囲選択は左下のボタンで切り替える
              selectionOnDrag={!touch || selectMode}
              selectionMode={SelectionMode.Partial}
              panOnDrag={touch ? !selectMode : [1, 2]}
              // ダブルクリックはブロックの中身を開くのに使うので、拡大には使わない
              zoomOnDoubleClick={false}
              onNodeDoubleClick={(_, flowNode) => {
                const node = diagram.nodes.find((n) => n.id === flowNode.id);
                if (node?.kind === "block") void openSubsystem(node);
              }}
              onPaneContextMenu={(event) => event.preventDefault()}
              onConnectStart={() => setConnecting(true)}
              onConnectEnd={() => setConnecting(false)}
              // つなぐ口を押してから、つなぎたい先の口を押してもつなげる（指で操作する端末向け）
              onClickConnectStart={() => setConnecting(true)}
              onClickConnectEnd={() => setConnecting(false)}
              fitView
              fitViewOptions={fitViewOptions}
            >
              <Background gap={2 * GRID} />
              <Controls>
                {touch && (
                  <ControlButton
                    className={selectMode ? "lc-control-on" : undefined}
                    onClick={() => setSelectMode((on) => !on)}
                    aria-pressed={selectMode}
                    aria-label={tr("範囲選択", "Box select")}
                    title={selectMode ? tr("範囲選択をやめる（ドラッグで画面を動かす）", "Stop box selection (drag to move the view)") : tr("範囲選択（ドラッグで囲んで選ぶ）", "Box select (drag to select)")}
                  >
                    <IconSelect />
                  </ControlButton>
                )}
              </Controls>
            </ReactFlow>
          </WireEditingContext>
        </div>
        {panelOpen ? (
          <>
            <Splitter
              axis="x"
              label={tr("サイドバーの幅", "Sidebar width")}
              onStart={() => (sideWidthAtDrag.current = sideWidth)}
              onDrag={(delta) => setSideWidth(Math.round(Math.min(SIDEBAR_LIMITS[1], Math.max(SIDEBAR_LIMITS[0], sideWidthAtDrag.current - delta))))}
            />
            <aside className="lc-inspector" style={{ width: sideWidth }} aria-label={tr("編集と伝達関数", "Properties and transfer function")}>
              <div className="lc-inspector-props">{propertyPanel}</div>
              <div className="lc-inspector-tabs" role="tablist" aria-label={tr("伝達関数と応答", "Transfer function and response")}>
                <button type="button" role="tab" aria-selected={sideTab === "derivation"} onClick={() => setSideTab("derivation")}>
                  {tr("伝達関数", "Transfer function")}
                </button>
                <button type="button" role="tab" aria-selected={sideTab === "response"} onClick={() => setSideTab("response")}>
                  {tr("応答", "Response")}
                </button>
              </div>
              <div className="lc-inspector-body">{sideTab === "derivation" ? derivationPanel : analysisPanel}</div>
            </aside>
          </>
        ) : (
          // パネルを隠している間は、選んだ要素の編集だけを、図の上に重ねて出す（選ぶたびに図の幅が変わらないように）
          selection.nodes.size + selection.wires.size > 0 && (
            <aside className="lc-inspector lc-inspector--floating" aria-label={tr("編集", "Properties")}>
              {propertyPanel}
            </aside>
          )
        )}
      </div>
    </section>
  );
}

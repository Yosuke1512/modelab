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
  Panel,
  ReactFlow,
  SelectionMode,
  useReactFlow,
} from "@xyflow/react";
import { useEffect, useId, useImperativeHandle, useMemo, useRef, useState, type Ref } from "react";
import { createPortal } from "react-dom";
import { copyFragment, pasteFragment, pasteOffset } from "../core/model/clipboard";
import { addNode, isSameDiagram, parameterOf, removeElements, updateWire } from "../core/model/edit";
import { createNode } from "../core/model/factory";
import { parseDiagram, serializeDiagram } from "../core/model/serialize";
import type { TfView } from "../core/derivation";
import type { BlockNode, Diagram, NodeKind, Point } from "../core/model/types";
import { changedParameters, type ParameterValues } from "../core/parameters";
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
import { VariablesPanel } from "./panels/VariablesPanel";
import { Toolbar } from "./panels/Toolbar";
import { useDerivation } from "./state/useDerivation";
import { useClipboardShortcuts } from "./state/useClipboardShortcuts";
import { useDiagramHistory } from "./state/useDiagramHistory";
import { useCompactLayout, useTouch } from "./state/useMediaQuery";
import { useSaveShortcuts } from "./state/useSaveShortcuts";
import { useUndoRedoShortcuts } from "./state/useUndoRedoShortcuts";
import { useUnsavedChangesWarning } from "./state/useUnsavedChangesWarning";

// 外から、このペインを操作するための窓口。
// apply: 図を編集する（子の図を保存したときに、親の図のブロックの式を更新する）。open: ファイルを開いて、今の図と置き換える
// diagram: いまの図。syncParameters: 結び付いた別の図で変わったパラメータの値を入れる
export type EditorHandle = {
  diagram: Diagram;
  syncParameters: (values: ParameterValues) => void;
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
  // 表示しているか（タブで選んでいるか）
  active: boolean;
  // ヘッダの中の、操作ボタンを置く場所
  toolbarSlot: HTMLElement | null;
  // 画面左下の、変数の表を置く場所
  variablesSlot: HTMLElement | null;
  // ブロックの中身の図（子の図）か
  linked?: boolean;
  // ブロックの中身の図を開く（file はこの図の保存先）
  onOpenSubsystem?: (block: BlockNode, file: DiagramFile) => void;
  // 親の図: 別のファイルを開く前の確認（false なら開かない）と、開いた後の知らせ
  confirmReplace?: () => boolean;
  onReplaced?: () => void;
  // 開いている・保存先のファイルが変わったときの知らせ
  onFileChange?: (file: DiagramFile) => void;
  // 保存した図と、未保存の変更の有無の知らせ
  onSaved?: (diagram: Diagram) => void;
  onDirtyChange?: (dirty: boolean) => void;
  // この図でパラメータの値が変わったときの知らせ（syncParameters で入れた値は知らせない）
  onParametersChange?: (values: ParameterValues) => void;
  // ワークスペースが変わるたびに増える数（伝達関数の数値の形を求め直す）
  workspaceVersion?: number;
  // 言語の文を黙って実行する（数値の形をワークスペースに書き出す）。エラーがあればその文を返す
  onEval?: (code: string) => Promise<string | undefined>;
};

// 端子のラベルを、変数の名前に使う形にする（"R(s)" → "R"、"\theta_{ref}" → "theta_ref"）
function labelKey(label: string): string {
  const plain = label.replace(/[\\{}\s]/g, "");
  return plain.replace(/(\(s\)|\(z\)|\(t\)|\[k\])$/, "");
}

const showError = (error: unknown) => alert(error instanceof Error ? error.message : String(error));

// 図全体を表示するときの余白。右上のパネル（幅 312px）に図が隠れないように、右を広く空ける
const FIT_VIEW_OPTIONS = { padding: { top: "40px", bottom: "40px", left: "40px", right: "360px" } } as const;
// スマホの画面では、パネルはキャンバスの下に出すので、四方とも同じ余白にする
const FIT_VIEW_COMPACT = { padding: "24px" } as const;

// スマホの画面で、キャンバスの下に切り替えて出すパネル
type Sheet = "properties" | "derivation";
const SHEETS: { sheet: Sheet; label: string }[] = [
  { sheet: "properties", label: "編集" },
  { sheet: "derivation", label: "伝達関数" },
];

export function Editor({
  ref,
  initialDiagram,
  initialSaved,
  initialFile,
  folder,
  active,
  toolbarSlot,
  variablesSlot,
  linked = false,
  onOpenSubsystem,
  confirmReplace,
  onReplaced,
  onFileChange,
  onSaved,
  onDirtyChange,
  onParametersChange,
  workspaceVersion,
  onEval,
}: Props) {
  const { diagram, canUndo, canRedo, actions } = useDiagramHistory(initialDiagram);
  const [highlight, setHighlight] = useState<Highlight | null>(null);
  const derivationState = useDerivation(diagram, workspaceVersion);
  const [analysisOpen, setAnalysisOpen] = useState(false);
  const { flowProps, selection, select, measured, routes } = useFlowBinding(diagram, actions, highlight);
  const { screenToFlowPosition, fitView } = useReactFlow();
  const [connecting, setConnecting] = useState(false);
  const compact = useCompactLayout();
  const touch = useTouch();
  const fitViewOptions = compact ? FIT_VIEW_COMPACT : FIT_VIEW_OPTIONS;
  // スマホの画面で開いているパネル（undefined なら閉じている）
  const [sheet, setSheet] = useState<Sheet>();
  // 指で操作する端末で、1 本指のドラッグを範囲選択に使うか（使わなければ画面を動かす）
  const [selectMode, setSelectMode] = useState(false);
  // 「上書き保存」の保存先（開いたファイルや、名前を付けて保存で選んだファイル）
  const [file, setFile] = useState<DiagramFile>(initialFile);
  useEffect(() => onFileChange?.(file), [file, onFileChange]);
  // 最後に開いた・保存した時点の図。編集は新しい図を作るので、要素が同じものかどうかで未保存の変更があるかがわかる
  // （元に戻すで保存した時点に戻れば、変更なしに戻る）
  const [savedDiagram, setSavedDiagram] = useState<Diagram>(initialSaved ?? diagram);
  const dirty = !isSameDiagram(diagram, savedDiagram);
  useUnsavedChangesWarning(dirty);
  useEffect(() => onDirtyChange?.(dirty), [dirty, onDirtyChange]);
  // パラメータの値の変化（元に戻す・やり直すも含む）を知らせる。
  // 別の図から届いた値（received）まで知らせると、2 つの図の間で値が往復してしまう
  const notified = useRef(initialSaved ?? initialDiagram);
  const received = useRef<ParameterValues>({});
  useEffect(() => {
    if (notified.current.parameters === diagram.parameters) return;
    const changed = Object.entries(changedParameters(notified.current, diagram)).filter(
      ([name, value]) => received.current[name] !== value,
    );
    notified.current = diagram;
    received.current = {};
    if (changed.length > 0) onParametersChange?.(Object.fromEntries(changed));
  }, [diagram, onParametersChange]);
  const syncParameters = (values: ParameterValues) => {
    for (const [name, value] of Object.entries(values)) {
      if (parameterOf(diagram, name) !== value) received.current[name] = value;
    }
    actions.syncParameters(values);
  };
  const canvasRef = useRef<HTMLDivElement>(null);
  // 図ごとに別の id にする（同じだと、背景の点の模様を別の図のもので描いてしまう）
  const flowId = `lc-flow${useId()}`;
  useUndoRedoShortcuts(actions.undo, actions.redo, active);
  // open は今の図・保存先を見るので、描画のたびに作り直す
  useImperativeHandle(ref, () => ({ diagram, apply: actions.apply, syncParameters, open: (handle) => void open(handle) }));

  // 画面の作りが変わったとき（スマホの画面との切り替え）は、図全体を表示し直す
  const lastCompact = useRef(compact);
  useEffect(() => {
    if (lastCompact.current === compact) return;
    lastCompact.current = compact;
    requestAnimationFrame(() => void fitView(fitViewOptions));
  }, [compact, fitView, fitViewOptions]);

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
    if (dirty && !window.confirm(`${file.name} に保存していない変更があります。保存せずに別の図を開きますか？`)) return;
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

  const openSubsystem = (block: BlockNode) => onOpenSubsystem?.(block, file);

  // 数値の形を、伝達関数の変数（初めの名前は T_RY のように、入力と出力のラベルから）にする
  const exportToWorkspace = async (tf: TfView) => {
    const { input, target } = derivationState;
    const suggested = input && target ? `T_${labelKey(input.label)}${labelKey(target.name)}` : "T";
    const name = window.prompt("書き出す変数の名前", /^[A-Za-z][A-Za-z0-9_]*$/.test(suggested) ? suggested : "T")?.trim();
    if (!name) return;
    if (!/^[A-Za-z][A-Za-z0-9_]*$/.test(name)) {
      showError(`「${name}」は変数の名前に使えません（英字で始まる英数字と _）`);
      return;
    }
    const list = (values: number[]) => `[${values.map(String).join(", ")}]`;
    const code = `${name} = tf(${list(tf.num)}, ${list(tf.den)}${tf.ts ? `, ${tf.ts}` : ""});`;
    const error = await onEval?.(code);
    if (error) showError(error);
  };

  const propertyPanel = (
    <PropertyPanel diagram={diagram} selection={selection} actions={actions} onOpenSubsystem={onOpenSubsystem && openSubsystem} />
  );
  const derivationPanel = (
    <DerivationPanel
      diagram={diagram}
      state={derivationState}
      onHighlight={setHighlight}
      analysisOpen={analysisOpen}
      onToggleAnalysis={() => setAnalysisOpen((open) => !open)}
      onExport={onEval && ((tf) => void exportToWorkspace(tf))}
    />
  );
  // 開いている間に図を変えて伝達関数を求められなくなっても、パネルは閉じずに知らせる（キャンバスの幅を変えないように）
  const { derivation, ratio, input, target } = derivationState;
  const closeAnalysis = () => setAnalysisOpen(false);
  const analysisPanel =
    analysisOpen &&
    (derivation?.result && ratio && input && target ? (
      <AnalysisPanel
        diagram={diagram}
        numerator={derivation.result.numerator}
        denominator={derivation.result.denominator}
        ratio={ratio}
        inputLabel={input.label}
        outputLabel={target.name}
        actions={actions}
        onClose={closeAnalysis}
      />
    ) : (
      <AnalysisUnavailable onClose={closeAnalysis} />
    ));

  // 応答パネルを右に出し入れして、キャンバスの幅が変わったら、図全体を表示し直す
  // （出すときは、伸びきってから表示し直す。onAnimationEnd を参照）
  const docked = !compact && analysisOpen;
  const lastDocked = useRef(docked);
  useEffect(() => {
    if (lastDocked.current === docked) return;
    lastDocked.current = docked;
    if (!docked) requestAnimationFrame(() => void fitView(fitViewOptions));
  }, [docked, fitView, fitViewOptions]);

  return (
    <section className={active ? "lc-pane" : "lc-pane lc-pane--hidden"}>
      {active &&
        toolbarSlot &&
        createPortal(
          <Toolbar
            canUndo={canUndo}
            canRedo={canRedo}
            onUndo={actions.undo}
            onRedo={actions.redo}
            onAdd={add}
            fileName={file.name}
            dirty={dirty}
            linked={linked}
            compact={compact}
            onSave={save}
            onSaveAs={saveAs}
            onExport={(format) => void exportImage(format)}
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
          />,
          toolbarSlot,
        )}
      {active && variablesSlot && createPortal(<VariablesPanel diagram={diagram} actions={actions} />, variablesSlot)}
      <div ref={canvasRef} className={connecting ? "lc-canvas lc-connecting" : "lc-canvas"}>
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
            // （範囲選択の間は、指のドラッグを画面の移動に取られないよう、移動を止める）
            selectionOnDrag={!touch || selectMode}
            selectionMode={SelectionMode.Partial}
            panOnDrag={touch ? !selectMode : [1, 2]}
            // ダブルクリックはブロックの中身を開くのに使うので、拡大には使わない
            zoomOnDoubleClick={false}
            onNodeDoubleClick={(_, flowNode) => {
              const node = diagram.nodes.find((n) => n.id === flowNode.id);
              if (node?.kind === "block") openSubsystem(node);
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
            {!compact && (
              <Panel position="top-right" className="lc-side">
                {propertyPanel}
                {derivationPanel}
              </Panel>
            )}
            <Background gap={2 * GRID} />
            <Controls>
              {touch && (
                <ControlButton
                  className={selectMode ? "lc-control-on" : undefined}
                  onClick={() => setSelectMode((on) => !on)}
                  aria-pressed={selectMode}
                  aria-label="範囲選択"
                  title={selectMode ? "範囲選択をやめる（ドラッグで画面を動かす）" : "範囲選択（ドラッグで囲んで選ぶ）"}
                >
                  <IconSelect />
                </ControlButton>
              )}
            </Controls>
          </ReactFlow>
        </WireEditingContext>
      </div>
      {docked && (
        <aside
          className="lc-analysis-dock"
          aria-label="応答"
          onAnimationEnd={(event) => {
            if (event.target === event.currentTarget) void fitView(fitViewOptions);
          }}
        >
          {analysisPanel}
        </aside>
      )}
      {compact && (
        <div className="lc-sheet">
          {sheet && <div className="lc-sheet-body">{sheet === "properties" ? propertyPanel : derivationPanel}</div>}
          <div className="lc-sheet-tabs" role="group" aria-label="パネル">
            {SHEETS.map(({ sheet: key, label }) => (
              <button
                key={key}
                type="button"
                aria-pressed={sheet === key}
                onClick={() => setSheet((open) => (open === key ? undefined : key))}
              >
                {label}
              </button>
            ))}
          </div>
        </div>
      )}
      {compact && analysisPanel && <div className="lc-analysis-overlay">{analysisPanel}</div>}
    </section>
  );
}

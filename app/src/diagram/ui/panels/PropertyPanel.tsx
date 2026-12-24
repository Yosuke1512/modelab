// 選択中の要素のプロパティ編集と削除。

import { useReactFlow } from "@xyflow/react";
import { useEffect, useRef, useState } from "react";
import { checkSyntax, type EvalError } from "../../../backend";
import { parseExpr } from "../../core/expr/parse";
import { exprToTex } from "../../core/expr/tex";
import {
  addSumInput,
  removeSumInput,
  updateNode,
  updateSumInput,
  updateWire,
} from "../../core/model/edit";
import { syncBlockPorts } from "../../core/model/blockPorts";
import {
  SIDES,
  type BlockNode,
  type Diagram,
  type DiagramNode,
  type NodeKind,
  type Side,
  type SumNode,
  type Wire,
} from "../../core/model/types";
import { labelToTex } from "../../core/tex/label";
import type { Selection } from "../flow/useFlowBinding";
import { IconTrash } from "../icons";
import { Tex } from "../math/Tex";
import type { DiagramActions } from "../state/useDiagramHistory";
import { tr, useLang } from "../../../i18n";

const kindName = (kind: NodeKind): string =>
  ({
    input: tr("入力端子", "Input terminal"),
    output: tr("出力端子", "Output terminal"),
    block: tr("伝達関数ブロック", "Transfer function block"),
    sum: tr("加え合わせ点", "Summing point"),
    branch: tr("引き出し点", "Branch point"),
    fromWorkspace: "From Workspace",
    toWorkspace: "To Workspace",
  })[kind];

const sideName = (side: Side): string => ({ left: tr("左", "Left"), right: tr("右", "Right"), top: tr("上", "Top"), bottom: tr("下", "Bottom") })[side];

// 入力中は確定せず、フォーカスが外れたとき（または Enter）に 1 回の編集として確定する。Esc で取り消す
function TextField({
  label,
  value,
  placeholder,
  onCommit,
}: {
  label: string;
  value: string;
  placeholder?: string;
  onCommit: (value: string) => void;
}) {
  return (
    <label className="lc-field">
      <span>{label}</span>
      <input
        key={value}
        defaultValue={value}
        placeholder={placeholder}
        onBlur={(event) => {
          const next = event.currentTarget.value.trim();
          if (next !== value) onCommit(next);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
          if (event.key === "Escape") {
            event.currentTarget.value = value;
            event.currentTarget.blur();
          }
        }}
      />
    </label>
  );
}

// ブロックの式。入力中も、どう読んだかを数式でプレビューする。確定の仕方は TextField と同じ
function ExprField({ node, actions }: { node: BlockNode; actions: DiagramActions }) {
  const saved = node.expr ?? "";
  const [draft, setDraft] = useState(saved);
  const cancelled = useRef(false);

  return (
    <>
      <label className="lc-field">
        <span>{tr("式（任意）", "Expression (optional)")}</span>
        <input
          value={draft}
          placeholder={tr("例: K/(s(s+1))", "e.g. K/(s(s+1))")}
          onChange={(event) => setDraft(event.currentTarget.value)}
          onBlur={() => {
            if (cancelled.current) {
              cancelled.current = false;
              return;
            }
            const expr = draft.trim();
            if (expr !== saved) actions.apply((d) => updateNode(d, node.id, "block", { expr: expr || undefined }));
          }}
          onKeyDown={(event) => {
            if (event.key === "Enter") event.currentTarget.blur();
            if (event.key === "Escape") {
              cancelled.current = true;
              setDraft(saved);
              event.currentTarget.blur();
            }
          }}
        />
      </label>
      <ExprPreview symbol={node.symbol} text={draft} />
    </>
  );
}

// 式の表示。四則演算と累乗だけの式は数式（TeX）で見せる。それ以外（tf(…) などの関数）は、modelab の言語で構文を確かめて、そのまま見せる
function ExprPreview({ symbol, text }: { symbol: string; text: string }) {
  if (!text.trim()) {
    const name = symbol.replace(/[\\{}]/g, "");
    return <p className="lc-hint">{tr(`式がなければ、記号と同じ名前のワークスペースの変数（${name}）を使います`, `Without an expression, the workspace variable named after the symbol (${name}) is used`)}</p>;
  }
  try {
    const tex = `\\displaystyle ${labelToTex(symbol)} = ${exprToTex(parseExpr(text))}`;
    return (
      <div className="lc-expr-preview">
        <Tex tex={tex} size={15} />
      </div>
    );
  } catch {
    return <SyntaxCheck text={text} />;
  }
}

function SyntaxCheck({ text }: { text: string }) {
  const [result, setResult] = useState<{ text: string; error: EvalError | null }>();
  useEffect(() => {
    let cancelled = false;
    void checkSyntax(text).then((error) => !cancelled && setResult({ text, error }));
    return () => {
      cancelled = true;
    };
  }, [text]);
  if (result?.text !== text) return null;
  if (result.error) return <p className="lc-error">{tr("読めません", "Cannot read")}: {result.error.message}</p>;
  return (
    <p className="lc-expr-text">
      <code>{text}</code>
    </p>
  );
}

function SideSelect({ value, options, onChange }: { value: Side; options: Side[]; onChange: (side: Side) => void }) {
  return (
    <select value={value} onChange={(event) => onChange(event.currentTarget.value as Side)}>
      {options.map((side) => (
        <option key={side} value={side}>
          {sideName(side)}
        </option>
      ))}
    </select>
  );
}

function SumEditor({ node, actions }: { node: SumNode; actions: DiagramActions }) {
  const used = new Set<Side>([node.outputSide, ...node.inputs.map((input) => input.side)]);
  const free = SIDES.filter((side) => !used.has(side));
  const optionsFor = (current: Side) => SIDES.filter((side) => side === current || !used.has(side));

  return (
    <>
      <div className="lc-field-label">{tr("入力", "Inputs")}</div>
      {node.inputs.map((input, i) => (
        <div className="lc-sum-row" key={i}>
          <SideSelect
            value={input.side}
            options={optionsFor(input.side)}
            onChange={(side) => actions.apply((d) => updateSumInput(d, node.id, i, { side }))}
          />
          <button
            type="button"
            className="lc-sign-button"
            title={tr("符号を切り替える", "Switch the sign")}
            onClick={() =>
              actions.apply((d) => updateSumInput(d, node.id, i, { sign: input.sign === "+" ? "-" : "+" }))
            }
          >
            {input.sign === "+" ? "+" : "−"}
          </button>
          <button
            type="button"
            disabled={node.inputs.length <= 1}
            onClick={() => actions.apply((d) => removeSumInput(d, node.id, i))}
          >
            {tr("削除", "Remove")}
          </button>
        </div>
      ))}
      {free.length > 0 && (
        <button type="button" onClick={() => actions.apply((d) => addSumInput(d, node.id, { side: free[0], sign: "+" }))}>
          {tr("入力を追加", "Add input")}
        </button>
      )}
      <label className="lc-field">
        <span>{tr("出力の辺", "Output side")}</span>
        <SideSelect
          value={node.outputSide}
          options={optionsFor(node.outputSide)}
          onChange={(outputSide) => actions.apply((d) => updateNode(d, node.id, "sum", { outputSide }))}
        />
      </label>
    </>
  );
}

// ブロックの中身を別の図（同じフォルダの .mld）で設計する
function SubsystemField({
  node,
  actions,
  onOpenSubsystem,
}: {
  node: BlockNode;
  actions: DiagramActions;
  onOpenSubsystem?: (block: BlockNode) => void;
}) {
  if (!node.ref) {
    if (!onOpenSubsystem) return null;
    return (
      <div className="lc-subsystem">
        <button type="button" onClick={() => onOpenSubsystem(node)}>
          {tr("中身を別の図で設計する", "Design the inside as another diagram")}
        </button>
        <p className="lc-hint">
          {tr(
            "ブロックのダブルクリックでも開けます。中身の図は、この図と同じフォルダに .mld で作ります",
            "You can also double-click the block. The inner diagram is created as a .mld file in the folder of this diagram",
          )}
        </p>
      </div>
    );
  }
  return (
    <div className="lc-subsystem">
      <span className="lc-field-label">{tr("中身の図", "Inner diagram")}</span>
      <div className="lc-subsystem-row">
        <span className="lc-subsystem-file">{node.ref}</span>
        {onOpenSubsystem && (
          <button type="button" onClick={() => onOpenSubsystem(node)}>
            {tr("開く", "Open")}
          </button>
        )}
        <button
          type="button"
          title={tr(
            "中身の図のファイルは消しません。ブロックは式（あれば）か、記号と同じ名前の変数を使うようになります",
            "The inner diagram file is kept. The block will use its expression (if any) or the variable named after its symbol",
          )}
          onClick={() => actions.apply((d) => syncBlockPorts(updateNode(d, node.id, "block", { ref: undefined }), node.id))}
        >
          {tr("結び付けを外す", "Unlink")}
        </button>
      </div>
      <p className="lc-hint">
        {tr(
          `${node.ref} の入力から出力への伝達関数を、このブロックの値にします。中身の図に入力端子・出力端子を足すと、ブロックのポートも増えます（上から順に並びます。中身の図を保存すると反映します）`,
          `The transfer functions from the inputs to the outputs of ${node.ref} are the values of this block. Adding input or output terminals to the inner diagram adds ports to the block, in order from the top (updated when the inner diagram is saved)`,
        )}
      </p>
    </div>
  );
}

function NodeEditor({
  node,
  actions,
  onOpenSubsystem,
}: {
  node: DiagramNode;
  actions: DiagramActions;
  onOpenSubsystem?: (block: BlockNode) => void;
}) {
  switch (node.kind) {
    case "input":
    case "output":
      return (
        <TextField
          label={tr("ラベル", "Label")}
          value={node.label}
          onCommit={(label) => label && actions.apply((d) => updateNode(d, node.id, node.kind, { label }))}
        />
      );
    case "block":
      return (
        <>
          <TextField
            label={tr("記号", "Symbol")}
            value={node.symbol}
            placeholder={tr("例: G_1, K, \\omega_n", "e.g. G_1, K, \\omega_n")}
            onCommit={(symbol) => symbol && actions.apply((d) => updateNode(d, node.id, "block", { symbol }))}
          />
          {/* 中身の図があるブロックは、中身の図の伝達関数を使うので、式の欄は出さない */}
          {!node.ref && <ExprField key={`${node.id}:${node.expr ?? ""}`} node={node} actions={actions} />}
          <SubsystemField node={node} actions={actions} onOpenSubsystem={onOpenSubsystem} />
          <label className="lc-check">
            <input
              type="checkbox"
              checked={node.flipped}
              onChange={(event) => {
                const flipped = event.currentTarget.checked;
                actions.apply((d) => updateNode(d, node.id, "block", { flipped }));
              }}
            />
            {tr("左右反転（右から左へ流す）", "Flip (flow from right to left)")}
          </label>
        </>
      );
    case "sum":
      return <SumEditor node={node} actions={actions} />;
    case "fromWorkspace":
      return (
        <>
          <TextField
            label={tr("変数（か式）", "Variable (or expression)")}
            value={node.variable}
            placeholder={tr("例: r、[t' u']", "e.g. r, [t' u']")}
            onCommit={(variable) => variable && actions.apply((d) => updateNode(d, node.id, node.kind, { variable }))}
          />
          <TextField
            label={tr("ラベル（省略できる）", "Label (optional)")}
            value={node.label ?? ""}
            placeholder={tr("例: R(s)", "e.g. R(s)")}
            onCommit={(label) => actions.apply((d) => updateNode(d, node.id, node.kind, { label: label || undefined }))}
          />
          <p className="lc-hint">
            {tr(
              "1 列目が時刻、2 列目が値の行列を、信号として出します（例: t = 0:0.01:10; r = [t' sin(t)']）。サンプルの間は直線でつなぎます",
              "Outputs a matrix with times in column 1 and values in column 2 as a signal (e.g. t = 0:0.01:10; r = [t' sin(t)']). Samples are joined by straight lines",
            )}
          </p>
        </>
      );
    case "toWorkspace":
      return (
        <>
          <TextField label={tr("変数", "Variable")} value={node.variable} placeholder={tr("例: y", "e.g. y")} onCommit={(variable) => variable && actions.apply((d) => updateNode(d, node.id, node.kind, { variable }))} />
          <TextField
            label={tr("ラベル（省略できる）", "Label (optional)")}
            value={node.label ?? ""}
            placeholder={tr("例: Y(s)", "e.g. Y(s)")}
            onCommit={(label) => actions.apply((d) => updateNode(d, node.id, node.kind, { label: label || undefined }))}
          />
          <p className="lc-hint">
            {tr(
              "ツールバーの「シミュレーション」を押すと、この信号を [時刻 値] の行列としてワークスペースに入れます（例: plot(y(:,1), y(:,2))）",
              "Press Simulate in the toolbar to put this signal into the workspace as a [time value] matrix (e.g. plot(y(:,1), y(:,2)))",
            )}
          </p>
        </>
      );
    case "branch":
      return <p className="lc-hint">{tr("設定項目はありません", "No properties")}</p>;
  }
}

function WireEditor({ wire, actions }: { wire: Wire; actions: DiagramActions }) {
  return (
    <>
      <TextField
        label={tr("ラベル", "Label")}
        value={wire.label ?? ""}
        placeholder={tr("例: E(s)", "e.g. E(s)")}
        onCommit={(label) => actions.apply((d) => updateWire(d, wire.id, { label: label || undefined }))}
      />
      {wire.waypoints?.length ? (
        <div className="lc-route-row">
          <span className="lc-hint">{tr("経路は手動で調整されています", "The route has been adjusted by hand")}</span>
          <button type="button" onClick={() => actions.apply((d) => updateWire(d, wire.id, { waypoints: undefined }))}>
            {tr("自動配線に戻す", "Reset to automatic routing")}
          </button>
        </div>
      ) : (
        <p className="lc-hint">{tr("線の上のつまみをドラッグすると、その区間を動かして経路を調整できます", "Drag the handles on the line to move its segments")}</p>
      )}
    </>
  );
}

export function PropertyPanel({
  diagram,
  selection,
  actions,
  onOpenSubsystem,
}: {
  diagram: Diagram;
  selection: Selection;
  actions: DiagramActions;
  // ブロックの中身の図を開く（開けないときは undefined）
  onOpenSubsystem?: (block: BlockNode) => void;
}) {
  useLang();
  const nodes = diagram.nodes.filter((node) => selection.nodes.has(node.id));
  const wires = diagram.wires.filter((wire) => selection.wires.has(wire.id));
  const count = nodes.length + wires.length;
  // Delete キーと同じ経路で消す（ノードにつながる信号線も消える）。キーボードのない端末用
  const { deleteElements } = useReactFlow();
  const remove = () => void deleteElements({ nodes: nodes.map(({ id }) => ({ id })), edges: wires.map(({ id }) => ({ id })) });

  return (
    <div className="lc-panel">
      {count === 0 && <p className="lc-hint">{tr("要素を選択すると、ここで編集できます", "Select an element to edit it here")}</p>}
      {count > 1 && <p className="lc-hint">{tr(`${count} 個の要素を選択中`, `${count} elements selected`)}</p>}
      {count === 1 && nodes[0] && (
        <>
          <h2 className="lc-panel-title">{kindName(nodes[0].kind)}</h2>
          <NodeEditor key={nodes[0].id} node={nodes[0]} actions={actions} onOpenSubsystem={onOpenSubsystem} />
        </>
      )}
      {count === 1 && wires[0] && (
        <>
          <h2 className="lc-panel-title">{tr("信号線", "Signal")}</h2>
          <WireEditor key={wires[0].id} wire={wires[0]} actions={actions} />
        </>
      )}
      {count > 0 && (
        <button type="button" className="lc-danger-button" onClick={remove} title={tr("削除 (Delete)", "Delete (Delete)")}>
          <IconTrash />
          {count > 1 ? tr(`${count} 個を削除`, `Delete ${count}`) : tr("削除", "Delete")}
        </button>
      )}
    </div>
  );
}

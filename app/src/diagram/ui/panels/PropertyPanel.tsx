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

const KIND_NAME: Record<NodeKind, string> = {
  input: "入力端子",
  output: "出力端子",
  block: "伝達関数ブロック",
  sum: "加え合わせ点",
  branch: "引き出し点",
};

const SIDE_NAME: Record<Side, string> = { left: "左", right: "右", top: "上", bottom: "下" };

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
  // 中身の図に結び付いたブロックの式は、中身の図から作るので直接は編集しない
  const linked = node.ref !== undefined;
  const saved = node.expr ?? "";
  const [draft, setDraft] = useState(saved);
  const cancelled = useRef(false);

  return (
    <>
      <label className="lc-field">
        <span>{linked ? "式（中身の図から作られます）" : "式（任意）"}</span>
        <input
          value={draft}
          readOnly={linked}
          placeholder="例: K/(s(s+1))"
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
    return <p className="lc-hint">式がなければ、記号と同じ名前のワークスペースの変数（{name}）を使います</p>;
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
  if (result.error) return <p className="lc-error">読めません: {result.error.message}</p>;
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
          {SIDE_NAME[side]}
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
      <div className="lc-field-label">入力</div>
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
            title="符号を切り替える"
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
            削除
          </button>
        </div>
      ))}
      {free.length > 0 && (
        <button type="button" onClick={() => actions.apply((d) => addSumInput(d, node.id, { side: free[0], sign: "+" }))}>
          入力を追加
        </button>
      )}
      <label className="lc-field">
        <span>出力の辺</span>
        <SideSelect
          value={node.outputSide}
          options={optionsFor(node.outputSide)}
          onChange={(outputSide) => actions.apply((d) => updateNode(d, node.id, "sum", { outputSide }))}
        />
      </label>
    </>
  );
}

// ブロックの中身を別の図（同じフォルダの JSON ファイル）で設計する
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
          中身を別の図で設計する
        </button>
        <p className="lc-hint">ブロックのダブルクリックでも開けます。中身の図は、この図と同じフォルダに JSON で保存します</p>
      </div>
    );
  }
  return (
    <div className="lc-subsystem">
      <span className="lc-field-label">中身の図</span>
      <div className="lc-subsystem-row">
        <span className="lc-subsystem-file">{node.ref}</span>
        {onOpenSubsystem && (
          <button type="button" onClick={() => onOpenSubsystem(node)}>
            開く
          </button>
        )}
        <button
          type="button"
          title="式はそのまま残します"
          onClick={() => actions.apply((d) => updateNode(d, node.id, "block", { ref: undefined }))}
        >
          結び付けを外す
        </button>
      </div>
      <p className="lc-hint">{node.ref} を保存すると、その伝達関数がこのブロックの式になります</p>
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
          label="ラベル"
          value={node.label}
          onCommit={(label) => label && actions.apply((d) => updateNode(d, node.id, node.kind, { label }))}
        />
      );
    case "block":
      return (
        <>
          <TextField
            label="記号"
            value={node.symbol}
            placeholder="例: G_1, K, \omega_n"
            onCommit={(symbol) => symbol && actions.apply((d) => updateNode(d, node.id, "block", { symbol }))}
          />
          <ExprField key={`${node.id}:${node.expr ?? ""}:${node.ref ?? ""}`} node={node} actions={actions} />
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
            左右反転（右から左へ流す）
          </label>
        </>
      );
    case "sum":
      return <SumEditor node={node} actions={actions} />;
    case "branch":
      return <p className="lc-hint">設定項目はありません</p>;
  }
}

function WireEditor({ wire, actions }: { wire: Wire; actions: DiagramActions }) {
  return (
    <>
      <TextField
        label="ラベル"
        value={wire.label ?? ""}
        placeholder="例: E(s)"
        onCommit={(label) => actions.apply((d) => updateWire(d, wire.id, { label: label || undefined }))}
      />
      {wire.waypoints?.length ? (
        <div className="lc-route-row">
          <span className="lc-hint">経路は手動で調整されています</span>
          <button type="button" onClick={() => actions.apply((d) => updateWire(d, wire.id, { waypoints: undefined }))}>
            自動配線に戻す
          </button>
        </div>
      ) : (
        <p className="lc-hint">線の上のつまみをドラッグすると、その区間を動かして経路を調整できます</p>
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
  const nodes = diagram.nodes.filter((node) => selection.nodes.has(node.id));
  const wires = diagram.wires.filter((wire) => selection.wires.has(wire.id));
  const count = nodes.length + wires.length;
  // Delete キーと同じ経路で消す（ノードにつながる信号線も消える）。キーボードのない端末用
  const { deleteElements } = useReactFlow();
  const remove = () => void deleteElements({ nodes: nodes.map(({ id }) => ({ id })), edges: wires.map(({ id }) => ({ id })) });

  return (
    <div className="lc-panel">
      {count === 0 && <p className="lc-hint">要素を選択すると、ここで編集できます</p>}
      {count > 1 && <p className="lc-hint">{count} 個の要素を選択中</p>}
      {count === 1 && nodes[0] && (
        <>
          <h2 className="lc-panel-title">{KIND_NAME[nodes[0].kind]}</h2>
          <NodeEditor key={nodes[0].id} node={nodes[0]} actions={actions} onOpenSubsystem={onOpenSubsystem} />
        </>
      )}
      {count === 1 && wires[0] && (
        <>
          <h2 className="lc-panel-title">信号線</h2>
          <WireEditor key={wires[0].id} wire={wires[0]} actions={actions} />
        </>
      )}
      {count > 0 && (
        <button type="button" className="lc-danger-button" onClick={remove} title="削除 (Delete)">
          <IconTrash />
          {count > 1 ? `${count} 個を削除` : "削除"}
        </button>
      )}
    </div>
  );
}

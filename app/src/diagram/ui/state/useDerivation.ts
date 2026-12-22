// 伝達関数を求める入力・出力の選択と、その導出結果。伝達関数パネルとボード線図で共有する。

import { useMemo, useState } from "react";
import { derive, type SignalRef } from "../../core/mason/derive";
import type { Diagram, InputNode } from "../../core/model/types";
import { labelToTex } from "../../core/tex/label";

export type Target = { key: string; name: string; caption: string; ref: SignalRef };

// 出力に選べる信号: 出力端子と、ラベル付きの信号線
function targetsOf(diagram: Diagram): Target[] {
  return [
    ...diagram.nodes.flatMap((node) =>
      node.kind === "output"
        ? [{ key: `output:${node.id}`, name: node.label, caption: node.label, ref: { kind: "output", nodeId: node.id } as const }]
        : [],
    ),
    ...diagram.wires.flatMap((wire) =>
      wire.label
        ? [{ key: `wire:${wire.id}`, name: wire.label, caption: `${wire.label}（信号線）`, ref: { kind: "wire", wireId: wire.id } as const }]
        : [],
    ),
  ];
}

export function useDerivation(diagram: Diagram) {
  const inputs = diagram.nodes.filter((node): node is InputNode => node.kind === "input");
  const targets = targetsOf(diagram);
  const [inputId, setInputId] = useState<string>();
  const [targetKey, setTargetKey] = useState<string>();
  const input = inputs.find((node) => node.id === inputId) ?? inputs[0];
  const target = targets.find((t) => t.key === targetKey) ?? targets[0];

  const derivation = useMemo(
    () => (input && target ? derive(diagram, input.id, target.ref) : undefined),
    // target は diagram と key から決まるので、key だけを見る
    [diagram, input?.id, target?.key],
  );

  // 例: \frac{Y(s)}{R(s)}
  const ratio = input && target ? `\\frac{${labelToTex(target.name)}}{${labelToTex(input.label)}}` : undefined;

  return { inputs, targets, input, target, setInputId, setTargetKey, derivation, ratio };
}

export type DerivationState = ReturnType<typeof useDerivation>;

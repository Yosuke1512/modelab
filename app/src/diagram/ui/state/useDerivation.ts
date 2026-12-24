// 伝達関数を求める入力・出力の選択と、その導出結果（記号の形と数値の形）。伝達関数パネルと応答パネルで共有する。
// 導出は Rust（Tauri のコマンド）で行う。図のつながり（ノードの位置と信号線の経路を除いたもの）・入出力・ワークスペースが
// 変わったときだけ求め直す。求め直している間は、前の結果を出したままにする（表示がちらつかないように）。

import { useEffect, useState } from "react";
import { deriveDiagram, diagramNumeric } from "../../../backend";
import type { Derivation, NumericView, SignalRef } from "../../core/derivation";
import { serializeDiagram } from "../../core/model/serialize";
import type { Diagram, InputNode } from "../../core/model/types";
import { labelToTex } from "../../core/tex/label";
import { tr, useLang } from "../../../i18n";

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
        ? [{ key: `wire:${wire.id}`, name: wire.label, caption: tr(`${wire.label}（信号線）`, `${wire.label} (signal)`), ref: { kind: "wire", wireId: wire.id } as const }]
        : [],
    ),
  ];
}

// 伝達関数に効くところだけを取り出した鍵（ノードの位置と信号線の経路は除く。動かしただけでは求め直さない）
export function structureKey(diagram: Diagram): string {
  return JSON.stringify({
    ts: diagram.ts,
    nodes: diagram.nodes.map(({ position: _, ...rest }) => rest),
    wires: diagram.wires.map(({ waypoints: _, ...rest }) => rest),
  });
}

const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

// 図のファイルの場所（中身の図を探す。file がなければ dir を使う）
export type DiagramPlace = { file?: string; dir: string };

// workspaceVersion: ワークスペースや図のファイルが変わるたびに増える（コンソールで Kp = 3 を実行したとき、中身の図を保存したときなど。
// 数値の形を求め直す）
export function useDerivation(diagram: Diagram, workspaceVersion = 0, place: DiagramPlace = { dir: "" }) {
  const inputs = diagram.nodes.filter((node): node is InputNode => node.kind === "input");
  const targets = targetsOf(diagram);
  const [inputId, setInputId] = useState<string>();
  const [targetKey, setTargetKey] = useState<string>();
  const input = inputs.find((node) => node.id === inputId) ?? inputs[0];
  const target = targets.find((t) => t.key === targetKey) ?? targets[0];

  // 言語を切り替えたら、図の注意点などの文を求め直す
  const lang = useLang();
  const requestKey = input && target ? `${input.id}\u0000${target.key}\u0000${structureKey(diagram)}\u0000${lang}` : undefined;
  const [derived, setDerived] = useState<{ key: string; derivation: Derivation }>();
  const [numericResult, setNumericResult] = useState<{ key: string; view: NumericView }>();

  // requestKey は、図のつながりと入出力から決まる（図そのものは、動かしただけでも変わるので見ない）
  useEffect(() => {
    if (!requestKey || !input || !target) return;
    let cancelled = false;
    deriveDiagram(serializeDiagram(diagram), input.id, target.ref).then(
      (derivation) => !cancelled && setDerived({ key: requestKey, derivation }),
      (error: unknown) => !cancelled && setDerived({ key: requestKey, derivation: { issues: [], error: messageOf(error) } }),
    );
    return () => {
      cancelled = true;
    };
  }, [requestKey]);

  const numericKey = requestKey && `${requestKey}\u0000${workspaceVersion}\u0000${place.file ?? ""}\u0000${place.dir}`;
  useEffect(() => {
    if (!numericKey || !input || !target) return;
    let cancelled = false;
    diagramNumeric(serializeDiagram(diagram), input.id, target.ref, place.file ?? null, place.dir).then(
      (view) => !cancelled && setNumericResult({ key: numericKey, view }),
      (error: unknown) => !cancelled && setNumericResult({ key: numericKey, view: { tf: null, problems: [], error: messageOf(error), variables: [] } }),
    );
    return () => {
      cancelled = true;
    };
  }, [numericKey]);

  const derivation = requestKey ? derived?.derivation : undefined;
  const numeric = requestKey ? numericResult?.view : undefined;
  // 例: \frac{Y(s)}{R(s)}
  const ratio = input && target ? `\\frac{${labelToTex(target.name)}}{${labelToTex(input.label)}}` : undefined;

  return { inputs, targets, input, target, setInputId, setTargetKey, derivation, numeric, ratio };
}

export type DerivationState = ReturnType<typeof useDerivation>;

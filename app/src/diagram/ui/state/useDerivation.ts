// 伝達関数を求める入力・出力の選択と、その導出結果（記号の形と数値の形）。伝達関数パネルと応答パネルで共有する。
// 導出は Rust（Tauri のコマンド）で行う。図のつながり（ノードの位置と信号線の経路を除いたもの）・入出力・ワークスペースが
// 変わったときだけ求め直す。求め直している間は、前の結果を出したままにする（表示がちらつかないように）。

import { useEffect, useState } from "react";
import { deriveDiagram, diagramNumeric } from "../../../backend";
import type { Derivation, NumericView, SignalRef } from "../../core/derivation";
import { serializeDiagram } from "../../core/model/serialize";
import type { Diagram } from "../../core/model/types";
import { labelToTex } from "../../core/tex/label";
import { tr, useLang } from "../../../i18n";

// tex は数式として見せる形。name と label は変数の名前や選択欄に使う
export type Source = { id: string; label: string; tex: string };
export type Target = { key: string; name: string; caption: string; tex: string; ref: SignalRef };

// ワークスペースの変数の名前は、添字にせず、そのままの立体の文字で見せる（\mathtt の字形は、フォントのあとから読む部分にあるので使えない）
const variableTex = (name: string) => `\\mathrm{${name.replace(/[\\{}$%&#^~]/g, "").replace(/_/g, "\\_")}}`;
const workspaceTex = (node: { label?: string; variable: string }) => (node.label ? labelToTex(node.label) : variableTex(node.variable));

// 入力に選べる信号: 入力端子と From Workspace
const sourcesOf = (diagram: Diagram): Source[] =>
  diagram.nodes.flatMap((node): Source[] => {
    if (node.kind === "input") return [{ id: node.id, label: node.label, tex: labelToTex(node.label) }];
    if (node.kind === "fromWorkspace") return [{ id: node.id, label: node.label || node.variable, tex: workspaceTex(node) }];
    return [];
  });

// 出力に選べる信号: 出力端子・To Workspace と、ラベル付きの信号線
function targetsOf(diagram: Diagram): Target[] {
  return [
    ...diagram.nodes.flatMap((node): Target[] => {
      const target = (name: string, tex: string): Target[] => [{ key: `output:${node.id}`, name, caption: name, tex, ref: { kind: "output", nodeId: node.id } }];
      if (node.kind === "output") return target(node.label, labelToTex(node.label));
      if (node.kind === "toWorkspace") return target(node.label || node.variable, workspaceTex(node));
      return [];
    }),
    ...diagram.wires.flatMap((wire) =>
      wire.label
        ? [{ key: `wire:${wire.id}`, name: wire.label, caption: tr(`${wire.label}（信号線）`, `${wire.label} (signal)`), tex: labelToTex(wire.label), ref: { kind: "wire", wireId: wire.id } as const }]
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
  const inputs = sourcesOf(diagram);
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
  const ratio = input && target ? `\\frac{${target.tex}}{${input.tex}}` : undefined;

  return { inputs, targets, input, target, setInputId, setTargetKey, derivation, numeric, ratio };
}

export type DerivationState = ReturnType<typeof useDerivation>;

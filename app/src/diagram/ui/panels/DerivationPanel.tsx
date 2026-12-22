// 伝達関数の導出結果と途中経過。項目にマウスを乗せると、図の対応する部分を強調表示する。

import { useMemo, useState } from "react";
import { buildCasRequest } from "../../cas/request";
import type { Poly } from "../../core/mason/poly";
import type { Diagram } from "../../core/model/types";
import type { Elements } from "../../core/sfg/build";
import { fractionTex, polyToTex } from "../../core/tex/poly";
import type { Tone } from "../../render/svg";
import type { Highlight } from "../flow/useFlowBinding";
import { IconChart } from "../icons";
import { MathLabel } from "../math/MathLabel";
import { Tex } from "../math/Tex";
import type { DerivationState } from "../state/useDerivation";
import { useSimplify } from "../state/useSimplify";

const RESULT_SIZE = 17;
const DETAIL_SIZE = 14;

type Hover = (elements: Elements, tone: Tone) => { onMouseEnter: () => void; onMouseLeave: () => void };

// 各ブロックの式を代入し、SymPy で s の有理関数に整理した結果
function ExpandSection({
  diagram,
  numerator,
  denominator,
  ratio,
  enabled,
  onEnable,
  hover,
}: {
  diagram: Diagram;
  numerator: Poly;
  denominator: Poly;
  ratio: string;
  enabled: boolean;
  onEnable: () => void;
  hover: Hover;
}) {
  const { request, problems } = useMemo(
    () => buildCasRequest(diagram, numerator, denominator),
    [diagram, numerator, denominator],
  );
  const state = useSimplify(request, enabled);
  const hasSymbolicBlocks = diagram.nodes.some((node) => node.kind === "block" && !node.expr?.trim());

  if (!enabled) {
    return (
      <div className="lc-expand">
        <button type="button" className="lc-accent-button" onClick={onEnable}>
          s の有理関数に展開
        </button>
        <p className="lc-hint">ブロックの式を代入して、SymPy で整理します。初回は SymPy の読み込みに数十秒かかります</p>
      </div>
    );
  }

  return (
    <div className="lc-expand">
      <div className="lc-field-label">s の有理関数</div>
      {problems.map((problem, i) => (
        <div key={i} className="lc-derive-item lc-issue" {...hover({ nodes: [problem.blockId], wires: [] }, "error")}>
          ブロック <MathLabel text={problem.symbol} size={DETAIL_SIZE} /> の{problem.message}
        </div>
      ))}
      {state.status === "loading" && (
        <p className="lc-hint">
          {state.firstLoad ? "SymPy を読み込んでいます（初回は数十秒かかります）…" : "計算しています…"}
        </p>
      )}
      {state.status === "error" && <p className="lc-error">SymPy での計算に失敗しました: {state.message}</p>}
      {state.status === "done" && (
        <>
          <div className="lc-derive-result">
            <Tex tex={`\\displaystyle ${ratio} = ${state.result.expanded}`} size={RESULT_SIZE} />
          </div>
          {state.result.factored && (
            <div className="lc-derive-result">
              <Tex tex={`\\displaystyle = ${state.result.factored}`} size={RESULT_SIZE} />
            </div>
          )}
        </>
      )}
      {problems.length === 0 && hasSymbolicBlocks && <p className="lc-hint">式のないブロックは記号のまま残します</p>}
    </div>
  );
}

export function DerivationPanel({
  diagram,
  state,
  onHighlight,
  analysisOpen,
  onToggleAnalysis,
}: {
  diagram: Diagram;
  state: DerivationState;
  onHighlight: (highlight: Highlight | null) => void;
  analysisOpen: boolean;
  onToggleAnalysis: () => void;
}) {
  const { inputs, targets, input, target, setInputId, setTargetKey, derivation, ratio } = state;
  // 一度展開を押したら、以後は図が変わるたびに展開し直す
  const [expandEnabled, setExpandEnabled] = useState(false);

  const hover: Hover = (elements, tone) => ({
    onMouseEnter: () => onHighlight({ elements, tone }),
    onMouseLeave: () => onHighlight(null),
  });

  if (!input || !target || !derivation || !ratio) {
    return (
      <div className="lc-panel">
        <h2 className="lc-panel-title">伝達関数</h2>
        <p className="lc-hint">入力端子と出力端子を置くと、ここに伝達関数を表示します</p>
      </div>
    );
  }

  const { result, error, issues } = derivation;

  return (
    <div className="lc-panel">
      <h2 className="lc-panel-title">伝達関数</h2>
      <div className="lc-derive-select">
        <label className="lc-field">
          <span>入力</span>
          <select value={input.id} onChange={(event) => setInputId(event.currentTarget.value)}>
            {inputs.map((node) => (
              <option key={node.id} value={node.id}>
                {node.label}
              </option>
            ))}
          </select>
        </label>
        <label className="lc-field">
          <span>出力</span>
          <select value={target.key} onChange={(event) => setTargetKey(event.currentTarget.value)}>
            {targets.map((t) => (
              <option key={t.key} value={t.key}>
                {t.caption}
              </option>
            ))}
          </select>
        </label>
      </div>

      {error && <p className="lc-error">{error}</p>}

      {result && (
        <>
          <div className="lc-derive-result">
            <Tex tex={`\\displaystyle ${ratio} = ${fractionTex(result.numerator, result.denominator)}`} size={RESULT_SIZE} />
          </div>
          {result.paths.length === 0 && <p className="lc-hint">入力から出力への経路がありません</p>}
          <button type="button" className="lc-analysis-toggle lc-accent-button" onClick={onToggleAnalysis}>
            <IconChart />
            {analysisOpen ? "ボード線図・応答を閉じる" : "ボード線図・応答を表示"}
          </button>

          <ExpandSection
            diagram={diagram}
            numerator={result.numerator}
            denominator={result.denominator}
            ratio={ratio}
            enabled={expandEnabled}
            onEnable={() => setExpandEnabled(true)}
            hover={hover}
          />

          <details className="lc-derive-details" open>
            <summary>途中経過</summary>

            <div className="lc-field-label">前向き経路</div>
            {result.paths.length === 0 && <p className="lc-hint">なし</p>}
            {result.paths.map((path, i) => (
              <div key={i} className="lc-derive-item" {...hover(path.elements, "path")}>
                <Tex
                  tex={`P_{${i + 1}} = ${polyToTex(path.gain)},\\quad \\Delta_{${i + 1}} = ${polyToTex(path.cofactor)}`}
                  size={DETAIL_SIZE}
                />
              </div>
            ))}

            <div className="lc-field-label">ループ</div>
            {result.loops.length === 0 && <p className="lc-hint">なし</p>}
            {result.loops.map((loop, i) => (
              <div key={i} className="lc-derive-item" {...hover(loop.elements, "path")}>
                <Tex tex={`L_{${i + 1}} = ${polyToTex(loop.gain)}`} size={DETAIL_SIZE} />
              </div>
            ))}

            {result.nonTouching.length > 0 && (
              <>
                <div className="lc-field-label">互いに接しないループの組</div>
                {result.nonTouching.map((combo, i) => (
                  <div key={i} className="lc-derive-item" {...hover(combo.elements, "path")}>
                    <Tex tex={combo.loops.map((l) => `L_{${l + 1}}`).join(" ")} size={DETAIL_SIZE} />
                  </div>
                ))}
              </>
            )}

            <div className="lc-field-label">グラフ行列式</div>
            <div className="lc-derive-item">
              <Tex tex={`\\Delta = ${polyToTex(result.denominator)}`} size={DETAIL_SIZE} />
            </div>
          </details>
        </>
      )}

      {issues.length > 0 && (
        <div className="lc-derive-issues">
          <div className="lc-field-label">図の注意点</div>
          {issues.map((issue, i) => (
            <div key={i} className="lc-derive-item lc-issue" {...hover(issue.elements, "error")}>
              {issue.subject}
              {issue.label && (
                <>
                  {" "}
                  <MathLabel text={issue.label} size={DETAIL_SIZE} />{" "}
                </>
              )}
              {issue.message}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

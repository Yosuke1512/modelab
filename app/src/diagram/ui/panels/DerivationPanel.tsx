// 伝達関数の導出結果（記号の形と数値の形）と途中経過。項目にマウスを乗せると、図の対応する部分を強調表示する。

import type { Elements, NumericView, TfView } from "../../core/derivation";
import type { Diagram } from "../../core/model/types";
import { fractionTex, polyToTex } from "../../core/tex/poly";
import type { Tone } from "../../render/svg";
import type { Highlight } from "../flow/useFlowBinding";
import { IconChart } from "../icons";
import { MathLabel } from "../math/MathLabel";
import { Tex } from "../math/Tex";
import type { DerivationState } from "../state/useDerivation";

const RESULT_SIZE = 17;
const DETAIL_SIZE = 14;

type Hover = (elements: Elements, tone: Tone) => { onMouseEnter: () => void; onMouseLeave: () => void };

// 数値の形: ブロックの式をワークスペースの変数で評価し、minreal で約分したもの
function NumericSection({
  diagram,
  view,
  ratio,
  hover,
  onExport,
}: {
  diagram: Diagram;
  view?: NumericView;
  ratio: string;
  hover: Hover;
  onExport?: (tf: TfView) => void;
}) {
  const blocksOf = (symbol: string) => diagram.nodes.filter((node) => node.kind === "block" && node.symbol === symbol).map((node) => node.id);
  return (
    <div className="lc-expand">
      <div className="lc-field-label">数値の形（ワークスペースの変数で評価）</div>
      {!view && <p className="lc-hint">計算しています…</p>}
      {view?.problems.map((problem, i) => (
        <div key={i} className="lc-derive-item lc-issue" {...hover({ nodes: blocksOf(problem.symbol), wires: [] }, "error")}>
          ブロック <MathLabel text={problem.symbol} size={DETAIL_SIZE} />: {problem.message}
        </div>
      ))}
      {view && view.problems.length > 0 && (
        <p className="lc-hint">式のないブロックは、記号と同じ名前の変数（G_{"{1}"} なら G_1）を使います。コンソールで値を決めると、計算し直します</p>
      )}
      {view?.error && <p className="lc-error">{view.error}</p>}
      {view?.tf && (
        <>
          <div className="lc-derive-result">
            <Tex tex={`\\displaystyle ${ratio} = ${view.tf.tex}`} size={RESULT_SIZE} />
          </div>
          {onExport && (
            <button type="button" className="lc-accent-button" onClick={() => onExport(view.tf!)} title="数値の形を、伝達関数の変数にする">
              ワークスペースに書き出す
            </button>
          )}
        </>
      )}
    </div>
  );
}

export function DerivationPanel({
  diagram,
  state,
  onHighlight,
  analysisOpen,
  onToggleAnalysis,
  onExport,
}: {
  diagram: Diagram;
  state: DerivationState;
  onHighlight: (highlight: Highlight | null) => void;
  analysisOpen: boolean;
  onToggleAnalysis: () => void;
  // 数値の形をワークスペースの変数にする
  onExport?: (tf: TfView) => void;
}) {
  const { inputs, targets, input, target, setInputId, setTargetKey, derivation, numeric, ratio } = state;

  const hover: Hover = (elements, tone) => ({
    onMouseEnter: () => onHighlight({ elements, tone }),
    onMouseLeave: () => onHighlight(null),
  });

  if (!input || !target || !ratio) {
    return (
      <div className="lc-panel">
        <h2 className="lc-panel-title">伝達関数</h2>
        <p className="lc-hint">入力端子と出力端子を置くと、ここに伝達関数を表示します</p>
      </div>
    );
  }
  if (!derivation) {
    return (
      <div className="lc-panel">
        <h2 className="lc-panel-title">伝達関数</h2>
        <p className="lc-hint">計算しています…</p>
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

          <NumericSection diagram={diagram} view={numeric} ratio={ratio} hover={hover} onExport={onExport} />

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

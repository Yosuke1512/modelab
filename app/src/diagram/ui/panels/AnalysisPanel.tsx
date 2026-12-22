// 選んでいる伝達関数の応答（ボード線図、ナイキスト線図、ステップ応答、ランプ応答、インパルス応答、CSV で読み込んだ入力に対する応答）。
// 文字パラメータの値は図（Diagram.parameters）に持ち、図と一緒に保存し、元に戻す／やり直すの対象にする。

import { useEffect, useMemo, useRef, useState, type RefObject } from "react";
import { POINTS_PER_DECADE, bode } from "../../core/freq/bode";
import { analyzeResponse, type ResponseAnalysis } from "../../core/freq/characteristics";
import { complex, type Complex } from "../../core/freq/complex";
import { buildFrequencyModel, type FrequencyModel } from "../../core/freq/model";
import { NYQUIST_POINTS_PER_DECADE, nyquist, nyquistExtent } from "../../core/freq/nyquist";
import { simulate } from "../../core/freq/simulate";
import { timeResponse, type ResponseKind } from "../../core/freq/time";
import type { Poly } from "../../core/mason/poly";
import { setParameter } from "../../core/model/edit";
import { DEFAULT_PARAMETER_VALUE, type Diagram } from "../../core/model/types";
import { formatCsv, parseSignalCsv, timeSignalName, type Signal } from "../../io/csv";
import { downloadBlob } from "../../io/download";
import { baseName } from "../../io/file";
import { LinePlot } from "../charts/LinePlot";
import { NyquistPlot } from "../charts/NyquistPlot";
import { DEFAULT_PLOT_WIDTH, MIN_PLOT_WIDTH, PlotWidthContext } from "../charts/plotWidth";
import {
  DB_STEPS,
  DEG_STEPS,
  GENERIC_STEPS,
  LOG_SLIDER,
  formatNumber,
  fromSliderPosition,
  toSliderPosition,
} from "../charts/scale";
import { IconClose, IconDownload, IconUpload } from "../icons";
import { MathLabel } from "../math/MathLabel";
import { Tex } from "../math/Tex";
import type { DiagramActions } from "../state/useDiagramHistory";

type Tab = "bode" | "nyquist" | ResponseKind | "csv";
const TABS: { id: Tab; label: string }[] = [
  { id: "bode", label: "ボード線図" },
  { id: "nyquist", label: "ナイキスト線図" },
  { id: "step", label: "ステップ応答" },
  { id: "ramp", label: "ランプ応答" },
  { id: "impulse", label: "インパルス応答" },
  { id: "csv", label: "CSV 入力" },
];

// 角周波数の範囲（10 のべき乗の指数）の選択肢
const DECADES = Array.from({ length: 12 }, (_, i) => i - 5);
// ゲインの縦軸に出す幅の上限（ゼロ点の近くで -300 dB のように落ち込んでも、全体が潰れないように）
const MAX_DB_SPAN = 160;
// 時間応答の数値の表の行数（0 〜 終わりの時刻を等分）
const TIME_TABLE_ROWS = 20;

const decadeLabel = (k: number) => (k < 0 ? (10 ** k).toFixed(-k) : String(10 ** k));
const isNumber = (text: string) => text.trim() !== "" && Number.isFinite(Number(text));
const formatValue = (v: number | undefined) => (v !== undefined && Number.isFinite(v) ? formatNumber(v) : "—");
const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

type Values = ReadonlyMap<string, number>;

type DecadeRange = { min: number; max: number };

type SetRange = (update: (range: DecadeRange) => DecadeRange) => void;

// 角周波数の範囲の選択欄（ボード線図とナイキスト線図で共通）
function FrequencyRange({ range, setRange }: { range: DecadeRange; setRange: SetRange }) {
  const setRangeMin = (min: number) => setRange((r) => ({ min, max: Math.max(r.max, min + 1) }));
  const setRangeMax = (max: number) => setRange((r) => ({ min: Math.min(r.min, max - 1), max }));
  return (
    <div className="lc-analysis-controls">
      <label className="lc-analysis-range">
        <span>ω</span>
        <select value={range.min} onChange={(event) => setRangeMin(Number(event.currentTarget.value))}>
          {DECADES.slice(0, -1).map((k) => (
            <option key={k} value={k}>
              {decadeLabel(k)}
            </option>
          ))}
        </select>
        <span>〜</span>
        <select value={range.max} onChange={(event) => setRangeMax(Number(event.currentTarget.value))}>
          {DECADES.slice(1).map((k) => (
            <option key={k} value={k}>
              {decadeLabel(k)}
            </option>
          ))}
        </select>
        <span>rad/s</span>
      </label>
    </div>
  );
}

function BodeView({
  model,
  values,
  valuesKey,
  range,
  setRange,
}: {
  model: FrequencyModel;
  values: Values;
  valuesKey: string;
  range: DecadeRange;
  setRange: SetRange;
}) {
  const [hover, setHover] = useState<number>();
  const data = useMemo(
    () => bode((w) => model.evaluate(complex(0, w), values), 10 ** range.min, 10 ** range.max),
    // values は valuesKey から決まる
    [model, valuesKey, range],
  );
  // 数値の表: 1/4 decade ごと
  const tableRows = data.w.map((_, i) => i).filter((i) => i % (POINTS_PER_DECADE / 4) === 0);

  return (
    <>
      <FrequencyRange range={range} setRange={setRange} />
      <p className="lc-analysis-readout">
        {hover === undefined
          ? "グラフにマウスを乗せる（指では触れる）と、その周波数での値を表示します"
          : `ω = ${formatNumber(data.w[hover])} rad/s　ゲイン ${
              Number.isFinite(data.magnitudeDb[hover]) ? `${data.magnitudeDb[hover].toFixed(2)} dB` : "—"
            }　位相 ${Number.isFinite(data.phaseDeg[hover]) ? `${data.phaseDeg[hover].toFixed(1)}°` : "—"}`}
      </p>
      <LinePlot
        title="ゲイン [dB]"
        x={data.w}
        xScale="log"
        series={[{ label: "ゲイン", values: data.magnitudeDb, tone: "primary" }]}
        steps={DB_STEPS}
        maxSpan={MAX_DB_SPAN}
        reference={0}
        hover={hover}
        onHover={setHover}
      />
      <LinePlot
        title="位相 [deg]"
        x={data.w}
        xScale="log"
        series={[{ label: "位相", values: data.phaseDeg, tone: "primary" }]}
        steps={DEG_STEPS}
        reference={-180}
        hover={hover}
        onHover={setHover}
      />
      <p className="lc-hint lc-analysis-axis">角周波数 ω [rad/s]（対数目盛り）</p>
      <details className="lc-analysis-table">
        <summary>数値の表</summary>
        <table>
          <thead>
            <tr>
              <th>ω [rad/s]</th>
              <th>ゲイン [dB]</th>
              <th>位相 [deg]</th>
            </tr>
          </thead>
          <tbody>
            {tableRows.map((i) => (
              <tr key={i}>
                <td>{formatNumber(data.w[i])}</td>
                <td>{Number.isFinite(data.magnitudeDb[i]) ? data.magnitudeDb[i].toFixed(2) : "—"}</td>
                <td>{Number.isFinite(data.phaseDeg[i]) ? data.phaseDeg[i].toFixed(1) : "—"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </>
  );
}

function NyquistView({
  model,
  values,
  valuesKey,
  range,
  setRange,
}: {
  model: FrequencyModel;
  values: Values;
  valuesKey: string;
  range: DecadeRange;
  setRange: SetRange;
}) {
  const [hover, setHover] = useState<number>();
  const data = useMemo(
    () => nyquist((w) => model.evaluate(complex(0, w), values), 10 ** range.min, 10 ** range.max),
    // values は valuesKey から決まる
    [model, valuesKey, range],
  );
  const extent = useMemo(() => nyquistExtent(data), [data]);
  // 数値の表: 1/4 decade ごと
  const tableRows = data.w.map((_, i) => i).filter((i) => i % (NYQUIST_POINTS_PER_DECADE / 4) === 0);
  const point = (i: number) => {
    const [re, im] = [data.re[i], data.im[i]];
    if (!Number.isFinite(re) || !Number.isFinite(im)) return "求められません";
    const magnitude = Math.hypot(re, im);
    const phase = (Math.atan2(im, re) * 180) / Math.PI;
    return `Re ${formatNumber(re)}　Im ${formatNumber(im)}　|T| ${formatNumber(magnitude)}（${(20 * Math.log10(magnitude)).toFixed(2)} dB）　∠T ${phase.toFixed(1)}°`;
  };

  return (
    <>
      <FrequencyRange range={range} setRange={setRange} />
      <p className="lc-analysis-readout">
        {hover === undefined
          ? "グラフにマウスを乗せる（指では触れる）と、最も近い点の値を表示します"
          : `ω = ${formatNumber(data.w[hover])} rad/s　${point(hover)}`}
      </p>
      <NyquistPlot data={data} extent={extent} hover={hover} onHover={setHover} />
      <p className="lc-hint lc-analysis-axis">
        横軸は実部 Re、縦軸は虚部 Im。矢印は ω が増える向き。灰色の円は |T| = 1
      </p>
      <p className="lc-hint">
        ナイキストの安定判別（-1 の点の周りの回り方）には、開ループ伝達関数を選んでください。ここでは選んでいる入出力の伝達関数を描いています
      </p>
      <details className="lc-analysis-table">
        <summary>数値の表</summary>
        <table>
          <thead>
            <tr>
              <th>ω [rad/s]</th>
              <th>実部 Re</th>
              <th>虚部 Im</th>
            </tr>
          </thead>
          <tbody>
            {tableRows.map((i) => (
              <tr key={i}>
                <td>{formatNumber(data.w[i])}</td>
                <td>{formatValue(data.re[i])}</td>
                <td>{formatValue(data.im[i])}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </details>
    </>
  );
}

// 極の一覧。共役な複素数の組は「a ± bj」とまとめる
function formatPoles(poles: Complex[]): string {
  if (poles.length === 0) return "なし";
  const used = new Set<number>();
  const parts: string[] = [];
  poles.forEach((p, i) => {
    if (used.has(i)) return;
    used.add(i);
    if (p.im === 0) {
      parts.push(formatNumber(p.re));
      return;
    }
    const j = poles.findIndex((q, k) => !used.has(k) && Math.abs(q.re - p.re) < 1e-9 * (1 + Math.abs(p.re)) && Math.abs(q.im + p.im) < 1e-9 * (1 + Math.abs(p.im)));
    if (j >= 0) {
      used.add(j);
      parts.push(`${formatNumber(p.re)} ± ${formatNumber(Math.abs(p.im))}j`);
    } else {
      parts.push(`${formatNumber(p.re)} ${p.im < 0 ? "−" : "+"} ${formatNumber(Math.abs(p.im))}j`);
    }
  });
  return parts.join(",  ");
}

// ごく小さい値は 0 と表示する（1 − y(∞) の計算誤差など）
const formatSmall = (v: number) => formatNumber(Math.abs(v) < 1e-9 ? 0 : v);
const formatTime = (v: number | undefined) => (v === undefined ? "—" : `${formatNumber(v)} s`);

// 安定性と極、ステップ応答の特性値、ランプ入力の定常偏差
function Characteristics({ analysis, kind }: { analysis: ResponseAnalysis; kind: ResponseKind }) {
  const { step } = analysis;
  const rows: [string, string][] = [];
  if (kind === "step" && step) {
    rows.push(["定常値 y(∞)", formatSmall(step.finalValue)], ["定常偏差 1 − y(∞)", formatSmall(1 - step.finalValue)]);
    if (step.finalValue !== 0) {
      rows.push(
        ["遅れ時間（50%）", formatTime(step.delayTime)],
        ["立ち上がり時間（10% → 90%）", formatTime(step.riseTime)],
        ["行き過ぎ時間", step.peakTime === undefined ? "行き過ぎなし" : formatTime(step.peakTime)],
        ["行き過ぎ量", `${step.overshootPercent.toFixed(1)} %`],
        ["整定時間（±2%）", formatTime(step.settlingTime2)],
        ["整定時間（±5%）", formatTime(step.settlingTime5)],
      );
    }
  }
  if (kind === "ramp" && analysis.rampError !== undefined) {
    rows.push([
      "定常偏差 r(∞) − y(∞)",
      Number.isFinite(analysis.rampError) ? formatSmall(analysis.rampError) : "∞（ランプ入力に追従できません）",
    ]);
  }

  return (
    <div className="lc-analysis-characteristics">
      <p>
        <strong>{analysis.stable ? "安定" : "安定でない"}</strong>
        {analysis.stable ? "（すべての極の実部が負）" : "（実部が 0 以上の極があるため、特性値は求められません）"}
      </p>
      <p>極: {formatPoles(analysis.poles)}</p>
      {rows.length > 0 && (
        <dl>
          {rows.map(([label, value]) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      )}
      {kind === "step" && step && step.finalValue === 0 && (
        <p className="lc-hint">定常値が 0 のため、立ち上がり時間などは求められません</p>
      )}
    </div>
  );
}

function TimeView({
  model,
  values,
  valuesKey,
  kind,
  title,
  tEnd,
  onTEnd,
}: {
  model: FrequencyModel;
  values: Values;
  valuesKey: string;
  kind: ResponseKind;
  title: string;
  tEnd: number;
  onTEnd: (tEnd: number) => void;
}) {
  const [tEndText, setTEndText] = useState(String(tEnd));
  const [hover, setHover] = useState<number>();
  // 伝達関数と特性値は、時間の範囲によらないので分けて計算する
  const transfer = useMemo(() => {
    try {
      const tf = model.rational(values);
      return { tf, analysis: analyzeResponse(tf) };
    } catch (error) {
      return { error: messageOf(error) };
    }
    // values は valuesKey から決まる
  }, [model, valuesKey]);
  const result = useMemo(() => {
    if (!transfer.tf) return { error: transfer.error };
    try {
      return { response: timeResponse(transfer.tf, kind, tEnd) };
    } catch (error) {
      return { error: messageOf(error) };
    }
  }, [transfer, kind, tEnd]);
  const tEndInvalid = !(isNumber(tEndText) && Number(tEndText) > 0);
  const response = result.response;
  const tableStep = response ? (response.t.length - 1) / TIME_TABLE_ROWS : 1;

  return (
    <>
      <div className="lc-analysis-controls">
        <label className="lc-analysis-range">
          <span>時間 0 〜</span>
          <input
            className="lc-analysis-time"
            inputMode="decimal"
            value={tEndText}
            aria-invalid={tEndInvalid}
            onChange={(event) => {
              const text = event.currentTarget.value;
              setTEndText(text);
              if (isNumber(text) && Number(text) > 0) onTEnd(Number(text));
            }}
          />
          <span>s</span>
        </label>
      </div>
      {tEndInvalid && <p className="lc-error">時間の範囲には正の数を入れてください</p>}
      {result.error && <p className="lc-error">{result.error}</p>}
      {response && (
        <>
          <p className="lc-analysis-readout">
            {hover === undefined
              ? "グラフにマウスを乗せる（指では触れる）と、その時刻での値を表示します"
              : `t = ${formatNumber(response.t[hover])} s　出力 ${formatValue(response.y[hover])}${
                  response.input ? `　入力 ${formatValue(response.input[hover])}` : ""
                }`}
          </p>
          {Math.abs(response.impulseWeight) > 1e-12 && (
            <p className="lc-hint">
              t = 0 に大きさ {formatNumber(response.impulseWeight)} のインパルス成分があります（グラフには描いていません）
            </p>
          )}
          <LinePlot
            title={title}
            x={response.t}
            xScale="linear"
            series={[
              ...(response.input ? [{ label: "入力 r(t)", values: response.input, tone: "muted" as const }] : []),
              { label: "出力 y(t)", values: response.y, tone: "primary" as const },
            ]}
            steps={GENERIC_STEPS}
            reference={0}
            hover={hover}
            onHover={setHover}
          />
          <p className="lc-hint lc-analysis-axis">時間 t [s]</p>
          {transfer.analysis && <Characteristics analysis={transfer.analysis} kind={kind} />}
          <details className="lc-analysis-table">
            <summary>数値の表</summary>
            <table>
              <thead>
                <tr>
                  <th>t [s]</th>
                  <th>出力 y(t)</th>
                  {response.input && <th>入力 r(t)</th>}
                </tr>
              </thead>
              <tbody>
                {Array.from({ length: TIME_TABLE_ROWS + 1 }, (_, row) => Math.round(row * tableStep)).map((i) => (
                  <tr key={i}>
                    <td>{formatNumber(response.t[i])}</td>
                    <td>{formatValue(response.y[i])}</td>
                    {response.input && <td>{formatValue(response.input[i])}</td>}
                  </tr>
                ))}
              </tbody>
            </table>
          </details>
        </>
      )}
    </>
  );
}

// 読み込んだ CSV の入力信号（タブを切り替えても保つ）
type LoadedCsv = { fileName: string; signal: Signal };

// 0 〜 count − 1 から、数値の表に出す行を等間隔に選ぶ
const tableIndices = (count: number) => [
  ...new Set(Array.from({ length: TIME_TABLE_ROWS + 1 }, (_, row) => Math.round((row * (count - 1)) / TIME_TABLE_ROWS))),
];

// CSV で読み込んだ入力信号に対する応答。結果は 時刻・入力・出力 の 3 列の CSV で書き出す
function CsvView({
  model,
  values,
  valuesKey,
  inputLabel,
  outputLabel,
  loaded,
  onLoad,
}: {
  model: FrequencyModel;
  values: Values;
  valuesKey: string;
  inputLabel: string;
  outputLabel: string;
  loaded?: LoadedCsv;
  onLoad: (loaded: LoadedCsv) => void;
}) {
  const fileInput = useRef<HTMLInputElement>(null);
  const [readError, setReadError] = useState<string>();
  const [hover, setHover] = useState<number>();
  const result = useMemo(() => {
    if (!loaded) return {};
    try {
      return { y: simulate(model.rational(values), loaded.signal.t, loaded.signal.u) };
    } catch (error) {
      return { error: messageOf(error) };
    }
    // values は valuesKey から決まる
  }, [model, valuesKey, loaded]);

  const read = async (file: File) => {
    try {
      onLoad({ fileName: file.name, signal: parseSignalCsv(await file.text()) });
      setReadError(undefined);
      setHover(undefined);
    } catch (error) {
      setReadError(`${file.name} を読み込めません。${messageOf(error)}`);
    }
  };

  const signal = loaded?.signal;
  const y = result.y;
  // 列の名前: CSV に見出しがあればそれを使い、なければ図の信号名（Y(s) → Y(t)）
  const timeName = signal?.header?.time || "t";
  const inputName = signal?.header?.value || timeSignalName(inputLabel);
  const outputName = timeSignalName(outputLabel);

  const exportCsv = () => {
    if (!loaded || !y) return;
    const csv = formatCsv([
      { name: timeName, values: loaded.signal.t },
      { name: inputName, values: loaded.signal.u },
      { name: outputName, values: y },
    ]);
    downloadBlob(new Blob([csv], { type: "text/csv" }), `${baseName(loaded.fileName)}-response.csv`);
  };

  return (
    <>
      <div className="lc-analysis-controls">
        <button type="button" onClick={() => fileInput.current?.click()}>
          <IconUpload />
          CSV を読み込む
        </button>
        <input
          ref={fileInput}
          type="file"
          accept=".csv,.tsv,.txt,text/csv,text/plain"
          hidden
          onChange={(event) => {
            const file = event.currentTarget.files?.[0];
            event.currentTarget.value = "";
            if (file) void read(file);
          }}
        />
        {signal && (
          <span className="lc-hint">
            {loaded.fileName}（{signal.t.length.toLocaleString()} 点、t = {formatNumber(signal.t[0])} 〜{" "}
            {formatNumber(signal.t[signal.t.length - 1])} s）
          </span>
        )}
        {y && (
          <button type="button" className="lc-accent-button" onClick={exportCsv}>
            <IconDownload />
            出力を CSV で書き出す
          </button>
        )}
      </div>
      <p className="lc-hint">
        {"1 列目に時刻 t [s]、2 列目に入力の値を並べた CSV（1 行目は見出しでもよい）を読み込み、選んでいる伝達関数に通した出力を計算します。" +
          "サンプルの間は直線でつなぎ、最初の時刻では静止している（初期値 0）とします。書き出す CSV は時刻・入力・出力の 3 列です"}
      </p>
      {readError && <p className="lc-error">{readError}</p>}
      {result.error && <p className="lc-error">{result.error}</p>}
      {signal && y && (
        <>
          <p className="lc-analysis-readout">
            {hover === undefined
              ? "グラフにマウスを乗せる（指では触れる）と、その時刻での値を表示します"
              : `t = ${formatNumber(signal.t[hover])} s　出力 ${formatValue(y[hover])}　入力 ${formatValue(signal.u[hover])}`}
          </p>
          <LinePlot
            title="CSV の入力に対する応答"
            x={signal.t}
            xScale="linear"
            series={[
              { label: `入力 ${inputName}`, values: signal.u, tone: "muted" },
              { label: `出力 ${outputName}`, values: y, tone: "primary" },
            ]}
            steps={GENERIC_STEPS}
            reference={0}
            hover={hover}
            onHover={setHover}
          />
          <p className="lc-hint lc-analysis-axis">時間 t [s]</p>
          <details className="lc-analysis-table">
            <summary>数値の表</summary>
            <table>
              <thead>
                <tr>
                  <th>t [s]</th>
                  <th>出力 {outputName}</th>
                  <th>入力 {inputName}</th>
                </tr>
              </thead>
              <tbody>
                {tableIndices(signal.t.length).map((i) => (
                  <tr key={i}>
                    <td>{formatNumber(signal.t[i])}</td>
                    <td>{formatValue(y[i])}</td>
                    <td>{formatValue(signal.u[i])}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </details>
        </>
      )}
    </>
  );
}

type Props = {
  diagram: Diagram;
  numerator: Poly;
  denominator: Poly;
  ratio: string; // 例: \frac{Y(s)}{R(s)}
  // 選んでいる入力・出力の信号名（例: R(s)、Y(s)）。CSV の列の名前に使う
  inputLabel: string;
  outputLabel: string;
  actions: DiagramActions;
  onClose: () => void;
};

export function AnalysisPanel({ diagram, numerator, denominator, ratio, inputLabel, outputLabel, actions, onClose }: Props) {
  const { model, problems } = useMemo(
    () => buildFrequencyModel(diagram, numerator, denominator),
    [diagram, numerator, denominator],
  );
  const [tab, setTab] = useState<Tab>("bode");
  // タブを切り替えても保つ: ボード線図の角周波数の範囲（10 のべき乗の指数）と、時間応答の終わりの時刻
  const [range, setRange] = useState<DecadeRange>({ min: -2, max: 3 });
  const [tEnd, setTEnd] = useState(10);
  const [csv, setCsv] = useState<LoadedCsv>();
  // 入力欄で入力中の文字列。確定（フォーカスが外れる・Enter）までは図に書き込まず、グラフだけに反映する
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  // Esc で取り消したときは、続くフォーカスの外れで確定しない
  const cancelled = useRef<string | undefined>(undefined);
  // グラフの幅はパネルの中身の幅に合わせる（スマホの画面ではパネルが画面の幅になる）
  const panel = useRef<HTMLDivElement>(null);
  const plotWidth = usePlotWidth(panel);

  const parameters = model?.parameters ?? [];
  const saved = (name: string) => diagram.parameters?.[name] ?? DEFAULT_PARAMETER_VALUE;
  // 入力中の文字列が数値として読めればそれを、読めなければ保存済みの値を使う
  const values = new Map(
    parameters.map((p) => {
      const draft = drafts[p.name];
      return [p.name, draft !== undefined && isNumber(draft) ? Number(draft) : saved(p.name)];
    }),
  );
  const invalid = parameters.filter((p) => drafts[p.name] !== undefined && !isNumber(drafts[p.name]));
  const valuesKey = JSON.stringify([...values]);

  const setDraft = (name: string, text: string | undefined) =>
    setDrafts((prev) => {
      const next = { ...prev };
      if (text === undefined) delete next[name];
      else next[name] = text;
      return next;
    });

  const commit = (name: string) => {
    const text = drafts[name];
    setDraft(name, undefined);
    if (text !== undefined && isNumber(text)) actions.apply((d) => setParameter(d, name, Number(text)));
  };

  // スライドバーのドラッグ 1 回分を、1 回の編集として履歴に積む
  const batchUntilPointerUp = () => {
    actions.begin();
    const end = () => {
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      actions.end();
    };
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  };

  const current = TABS.find((t) => t.id === tab)!;

  return (
    <PlotWidthContext value={plotWidth}>
      <div ref={panel} className="lc-panel lc-analysis">
        <div className="lc-analysis-header">
          <h2 className="lc-panel-title">
            応答 <Tex tex={ratio} size={14} />
          </h2>
          <button type="button" className="lc-icon-button" onClick={onClose} aria-label="応答を閉じる" title="閉じる">
            <IconClose />
          </button>
        </div>

        <div className="lc-tabs" role="tablist">
          {TABS.map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={t.id === tab}
              className="lc-tab"
              onClick={() => setTab(t.id)}
            >
              {t.label}
            </button>
          ))}
        </div>

        {problems.map((problem, i) => (
          <p key={i} className="lc-error">
            ブロック <MathLabel text={problem.symbol} size={14} /> の{problem.message}
          </p>
        ))}

        {model && parameters.length > 0 && (
          <div className="lc-analysis-params">
            {parameters.map((p) => (
              <div key={p.name} className="lc-analysis-param">
                <label className="lc-analysis-param-value">
                  <Tex tex={p.tex} size={15} />
                  <span>=</span>
                  <input
                    inputMode="decimal"
                    value={drafts[p.name] ?? String(saved(p.name))}
                    aria-invalid={invalid.includes(p)}
                    onChange={(event) => setDraft(p.name, event.currentTarget.value)}
                    onBlur={() => {
                      if (cancelled.current === p.name) {
                        cancelled.current = undefined;
                        return;
                      }
                      commit(p.name);
                    }}
                    onKeyDown={(event) => {
                      if (event.key === "Enter") event.currentTarget.blur();
                      if (event.key === "Escape") {
                        cancelled.current = p.name;
                        setDraft(p.name, undefined);
                        event.currentTarget.blur();
                      }
                    }}
                  />
                </label>
                <input
                  type="range"
                  min={LOG_SLIDER.min}
                  max={LOG_SLIDER.max}
                  step={LOG_SLIDER.step}
                  value={toSliderPosition(values.get(p.name) ?? DEFAULT_PARAMETER_VALUE)}
                  aria-label={`${p.name} のスライドバー`}
                  title="0.001〜1000（対数目盛り）"
                  onPointerDown={batchUntilPointerUp}
                  onChange={(event) => {
                    const value = Number(fromSliderPosition(Number(event.currentTarget.value)));
                    setDraft(p.name, undefined);
                    actions.apply((d) => setParameter(d, p.name, value));
                  }}
                />
              </div>
            ))}
            <p className="lc-hint lc-analysis-slider-hint">
              値は図と一緒に保存されます。スライドバーは 0.001〜1000 の対数目盛り。0 や負の値は数値で入力してください
            </p>
          </div>
        )}
        {invalid.length > 0 && <p className="lc-error">パラメータには数値を入れてください</p>}

        {model &&
          (tab === "bode" ? (
            <BodeView model={model} values={values} valuesKey={valuesKey} range={range} setRange={setRange} />
          ) : tab === "nyquist" ? (
            <NyquistView model={model} values={values} valuesKey={valuesKey} range={range} setRange={setRange} />
          ) : tab === "csv" ? (
            <CsvView
              model={model}
              values={values}
              valuesKey={valuesKey}
              inputLabel={inputLabel}
              outputLabel={outputLabel}
              loaded={csv}
              onLoad={setCsv}
            />
          ) : (
            <TimeView
              key={tab}
              model={model}
              values={values}
              valuesKey={valuesKey}
              kind={tab}
              title={current.label}
              tEnd={tEnd}
              onTEnd={setTEnd}
            />
          ))}
      </div>
    </PlotWidthContext>
  );
}

// 応答パネルを開いたまま図を変えて、伝達関数を求められなくなったときに、パネルの代わりに出す
export function AnalysisUnavailable({ onClose }: { onClose: () => void }) {
  return (
    <div className="lc-panel lc-analysis">
      <div className="lc-analysis-header">
        <h2 className="lc-panel-title">応答</h2>
        <button type="button" className="lc-icon-button" onClick={onClose} aria-label="応答を閉じる" title="閉じる">
          <IconClose />
        </button>
      </div>
      <p className="lc-hint">伝達関数を求められないため、応答を表示できません。伝達関数パネルで入力と出力を選び、図を直すと表示します</p>
    </div>
  );
}

// 要素の中身の幅（左右の余白を除く）から、グラフの幅を決める
function usePlotWidth(ref: RefObject<HTMLElement | null>): number {
  const [width, setWidth] = useState(DEFAULT_PLOT_WIDTH);
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const observer = new ResizeObserver(() => {
      const style = getComputedStyle(element);
      const inner = element.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
      setWidth(Math.max(MIN_PLOT_WIDTH, Math.min(DEFAULT_PLOT_WIDTH, Math.floor(inner))));
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [ref]);
  return width;
}

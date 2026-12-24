// 選んでいる伝達関数の応答（ボード線図、ナイキスト線図、ステップ応答、ランプ応答、インパルス応答、CSV で読み込んだ入力に対する応答）。
// 伝達関数は、伝達関数パネルの数値の形（ブロックの式をワークスペースの変数で評価したもの）を使い、計算は Rust（フェーズ 2 の関数）で行う。
// 式の変数は、入力欄とスライドバーで変えられる。変えた値はワークスペースの変数に書き込む（コンソールで代入したのと同じ扱い）。

import { useEffect, useRef, useState, type RefObject } from "react";
import { tfBode, tfNyquist, tfSimulate, tfTime, type Analysis, type BodeData, type NyquistData, type ResponseKind, type TimeData } from "../../../backend";
import type { DiagramVariable, NumericView, TfView } from "../../core/derivation";
import { formatCsv, parseSignalCsv, timeSignalName, type Signal } from "../../io/csv";
import { baseName, exportFile, type DiagramFile } from "../../io/file";
import { LinePlot } from "../charts/LinePlot";
import { NyquistPlot } from "../charts/NyquistPlot";
import { DEFAULT_PLOT_WIDTH, MIN_PLOT_WIDTH, PlotWidthContext } from "../charts/plotWidth";
import { DB_STEPS, DEG_STEPS, GENERIC_STEPS, LOG_SLIDER, formatNumber, fromSliderPosition, toSliderPosition } from "../charts/scale";
import { IconDownload, IconUpload } from "../icons";
import { MathLabel } from "../math/MathLabel";
import { Tex } from "../math/Tex";
import { tr, useLang } from "../../../i18n";

type Tab = "bode" | "nyquist" | ResponseKind | "csv";
const tabs = (): { id: Tab; label: string }[] => [
  { id: "bode", label: tr("ボード線図", "Bode") },
  { id: "nyquist", label: tr("ナイキスト線図", "Nyquist") },
  { id: "step", label: tr("ステップ応答", "Step") },
  { id: "ramp", label: tr("ランプ応答", "Ramp") },
  { id: "impulse", label: tr("インパルス応答", "Impulse") },
  { id: "csv", label: tr("CSV 入力", "CSV input") },
];

// 角周波数の範囲（10 のべき乗の指数）の選択肢
const DECADES = Array.from({ length: 12 }, (_, i) => i - 5);
// ゲインの縦軸に出す幅の上限（ゼロ点の近くで -300 dB のように落ち込んでも、全体が潰れないように）
const MAX_DB_SPAN = 160;
// 時間応答の数値の表の行数（0 〜 終わりの時刻を等分）
const TIME_TABLE_ROWS = 20;
// 1 decade あたりの点の数（Rust の freq と同じ。数値の表は 1/4 decade ごと）
const BODE_POINTS_PER_DECADE = 80;
const NYQUIST_POINTS_PER_DECADE = 400;

const decadeLabel = (k: number) => (k < 0 ? (10 ** k).toFixed(-k) : String(10 ** k));
const isNumber = (text: string) => text.trim() !== "" && Number.isFinite(Number(text));
// Rust の NaN は JSON で null になる
const orNaN = (values: (number | null)[]) => values.map((v) => v ?? Number.NaN);
const formatValue = (v: number | null | undefined) => (v !== undefined && v !== null && Number.isFinite(v) ? formatNumber(v) : "—");
const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

// key が変わるたびに run をやり直す。やり直している間は前の結果を出したまま（グラフがちらつかないように）。古い結果は捨てる
function useComputed<T>(key: string | undefined, run: () => Promise<T>): { value?: T; error?: string } {
  const [state, setState] = useState<{ key: string; value?: T; error?: string }>();
  useEffect(() => {
    if (key === undefined) return;
    let cancelled = false;
    run().then(
      (value) => !cancelled && setState({ key, value }),
      (error: unknown) => !cancelled && setState({ key, error: messageOf(error) }),
    );
    return () => {
      cancelled = true;
    };
    // run は key から決まる
  }, [key]);
  if (key === undefined || !state) return {};
  return state.key === key || state.value !== undefined ? state : {};
}

type DecadeRange = { min: number; max: number };

type SetRange = (update: (range: DecadeRange) => DecadeRange) => void;

// 角周波数の範囲の選択欄（ボード線図とナイキスト線図で共通）
function FrequencyRange({ range, setRange, ts }: { range: DecadeRange; setRange: SetRange; ts: number | null }) {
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
        {ts !== null && <span className="lc-hint">{tr(`（離散時間の系は π/Ts = ${formatNumber(Math.PI / ts)} rad/s まで）`, `(up to π/Ts = ${formatNumber(Math.PI / ts)} rad/s for a discrete-time system)`)}</span>}
      </label>
    </div>
  );
}

function BodeView({ tf, range, setRange }: { tf: TfView; range: DecadeRange; setRange: SetRange }) {
  const [hover, setHover] = useState<number>();
  const result = useComputed<BodeData>(JSON.stringify([tf.num, tf.den, tf.ts, range]), () => tfBode(tf, 10 ** range.min, 10 ** range.max));
  const data = result.value && { w: result.value.w, db: orNaN(result.value.magnitudeDb), phase: orNaN(result.value.phaseDeg) };
  // 数値の表: 1/4 decade ごと
  const tableRows = data ? data.w.map((_, i) => i).filter((i) => i % (BODE_POINTS_PER_DECADE / 4) === 0) : [];

  return (
    <>
      <FrequencyRange range={range} setRange={setRange} ts={tf.ts} />
      {result.error && <p className="lc-error">{result.error}</p>}
      {data && (
        <>
          <p className="lc-analysis-readout">
            {hover === undefined
              ? tr("マウスを乗せると、その周波数での値を表示します", "Hover over the plot to show the values at that frequency")
              : `ω = ${formatNumber(data.w[hover])} rad/s　${tr("ゲイン", "Gain")} ${Number.isFinite(data.db[hover]) ? `${data.db[hover].toFixed(2)} dB` : "—"}　${tr("位相", "Phase")} ${
                  Number.isFinite(data.phase[hover]) ? `${data.phase[hover].toFixed(1)}°` : "—"
                }`}
          </p>
          <LinePlot
            title={tr("ゲイン [dB]", "Gain [dB]")}
            x={data.w}
            xScale="log"
            series={[{ label: tr("ゲイン", "Gain"), values: data.db, tone: "primary" }]}
            steps={DB_STEPS}
            maxSpan={MAX_DB_SPAN}
            reference={0}
            hover={hover}
            onHover={setHover}
          />
          <LinePlot
            title={tr("位相 [deg]", "Phase [deg]")}
            x={data.w}
            xScale="log"
            series={[{ label: tr("位相", "Phase"), values: data.phase, tone: "primary" }]}
            steps={DEG_STEPS}
            reference={-180}
            hover={hover}
            onHover={setHover}
          />
          <p className="lc-hint lc-analysis-axis">{tr("角周波数 ω [rad/s]（対数目盛り）", "Angular frequency ω [rad/s] (log scale)")}</p>
          <details className="lc-analysis-table">
            <summary>{tr("数値の表", "Table of values")}</summary>
            <table>
              <thead>
                <tr>
                  <th>ω [rad/s]</th>
                  <th>{tr("ゲイン [dB]", "Gain [dB]")}</th>
                  <th>{tr("位相 [deg]", "Phase [deg]")}</th>
                </tr>
              </thead>
              <tbody>
                {tableRows.map((i) => (
                  <tr key={i}>
                    <td>{formatNumber(data.w[i])}</td>
                    <td>{Number.isFinite(data.db[i]) ? data.db[i].toFixed(2) : "—"}</td>
                    <td>{Number.isFinite(data.phase[i]) ? data.phase[i].toFixed(1) : "—"}</td>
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

function NyquistView({ tf, range, setRange }: { tf: TfView; range: DecadeRange; setRange: SetRange }) {
  const [hover, setHover] = useState<number>();
  const result = useComputed<NyquistData>(JSON.stringify([tf.num, tf.den, tf.ts, range]), () => tfNyquist(tf, 10 ** range.min, 10 ** range.max));
  const raw = result.value;
  const data = raw && { w: raw.w, re: orNaN(raw.re), im: orNaN(raw.im) };
  const extent = raw && { xMin: raw.extent[0], xMax: raw.extent[1], yMin: raw.extent[2], yMax: raw.extent[3] };
  // 数値の表: 1/4 decade ごと
  const tableRows = data ? data.w.map((_, i) => i).filter((i) => i % (NYQUIST_POINTS_PER_DECADE / 4) === 0) : [];
  const point = (i: number) => {
    if (!data) return "";
    const [re, im] = [data.re[i], data.im[i]];
    if (!Number.isFinite(re) || !Number.isFinite(im)) return tr("求められません", "Cannot be computed");
    const magnitude = Math.hypot(re, im);
    const phase = (Math.atan2(im, re) * 180) / Math.PI;
    return `Re ${formatNumber(re)}　Im ${formatNumber(im)}　|T| ${formatNumber(magnitude)}（${(20 * Math.log10(magnitude)).toFixed(2)} dB）　∠T ${phase.toFixed(1)}°`;
  };

  return (
    <>
      <FrequencyRange range={range} setRange={setRange} ts={tf.ts} />
      {result.error && <p className="lc-error">{result.error}</p>}
      {data && extent && (
        <>
          <p className="lc-analysis-readout">
            {hover === undefined
              ? tr("マウスを乗せると、最も近い点の値を表示します", "Hover over the plot to show the values at the nearest point")
              : `ω = ${formatNumber(data.w[hover])} rad/s　${point(hover)}`}
          </p>
          <NyquistPlot data={data} extent={extent} hover={hover} onHover={setHover} />
          <p className="lc-hint lc-analysis-axis">
            {tr("横軸は実部 Re、縦軸は虚部 Im。矢印は ω が増える向き。灰色の円は |T| = 1", "Real part Re (horizontal) and imaginary part Im (vertical). Arrows point to increasing ω. The gray circle is |T| = 1")}
          </p>
          <p className="lc-hint">
            {tr(
              "ナイキストの安定判別（-1 の点の周りの回り方）には、開ループ伝達関数を選んでください。ここでは選んでいる入出力の伝達関数を描いています",
              "For the Nyquist stability criterion (encirclements of −1), select the open-loop transfer function. This plot shows the transfer function of the selected input and output",
            )}
          </p>
          <details className="lc-analysis-table">
            <summary>{tr("数値の表", "Table of values")}</summary>
            <table>
              <thead>
                <tr>
                  <th>ω [rad/s]</th>
                  <th>{tr("実部 Re", "Real Re")}</th>
                  <th>{tr("虚部 Im", "Imag Im")}</th>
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
      )}
    </>
  );
}

// 極の一覧。共役な複素数の組は「a ± bj」とまとめる
function formatPoles(poles: [number, number][]): string {
  if (poles.length === 0) return tr("なし", "none");
  const used = new Set<number>();
  const parts: string[] = [];
  poles.forEach(([re, im], i) => {
    if (used.has(i)) return;
    used.add(i);
    if (im === 0) {
      parts.push(formatNumber(re));
      return;
    }
    const j = poles.findIndex(([r, m], k) => !used.has(k) && Math.abs(r - re) < 1e-9 * (1 + Math.abs(re)) && Math.abs(m + im) < 1e-9 * (1 + Math.abs(im)));
    if (j >= 0) {
      used.add(j);
      parts.push(`${formatNumber(re)} ± ${formatNumber(Math.abs(im))}j`);
    } else {
      parts.push(`${formatNumber(re)} ${im < 0 ? "−" : "+"} ${formatNumber(Math.abs(im))}j`);
    }
  });
  return parts.join(",  ");
}

// ごく小さい値は 0 と表示する（1 − y(∞) の計算誤差など）
const formatSmall = (v: number) => formatNumber(Math.abs(v) < 1e-9 ? 0 : v);
const formatTime = (v: number | null) => (v === null ? "—" : `${formatNumber(v)} s`);

// 安定性と極、ステップ応答の特性値、ランプ入力の定常偏差
function Characteristics({ analysis, kind, discrete }: { analysis: Analysis; kind: ResponseKind; discrete: boolean }) {
  const { step } = analysis;
  const rows: [string, string][] = [];
  if (kind === "step" && step) {
    rows.push([tr("定常値 y(∞)", "Final value y(∞)"), formatSmall(step.finalValue)], [tr("定常偏差 1 − y(∞)", "Steady-state error 1 − y(∞)"), formatSmall(1 - step.finalValue)]);
    if (step.finalValue !== 0) {
      rows.push(
        [tr("遅れ時間（50%）", "Delay time (50%)"), formatTime(step.delayTime)],
        [tr("立ち上がり時間（10% → 90%）", "Rise time (10% → 90%)"), formatTime(step.riseTime)],
        [tr("行き過ぎ時間", "Peak time"), step.peakTime === null ? tr("行き過ぎなし", "no overshoot") : formatTime(step.peakTime)],
        [tr("行き過ぎ量", "Overshoot"), `${step.overshootPercent.toFixed(1)} %`],
        [tr("整定時間（±2%）", "Settling time (±2%)"), formatTime(step.settlingTime2)],
        [tr("整定時間（±5%）", "Settling time (±5%)"), formatTime(step.settlingTime5)],
      );
    }
  }
  if (kind === "ramp" && analysis.rampError !== null) {
    rows.push([
      tr("定常偏差 r(∞) − y(∞)", "Steady-state error r(∞) − y(∞)"),
      Number.isFinite(analysis.rampError) ? formatSmall(analysis.rampError) : tr("∞（ランプ入力に追従できません）", "∞ (cannot follow a ramp input)"),
    ]);
  }
  const condition = discrete ? tr("すべての極の絶対値が 1 未満", "all poles have magnitude less than 1") : tr("すべての極の実部が負", "all poles have negative real parts");
  const failed = discrete
    ? tr("絶対値が 1 以上の極があるため、特性値は求められません", "a pole has magnitude 1 or more, so the characteristics cannot be computed")
    : tr("実部が 0 以上の極があるため、特性値は求められません", "a pole has a nonnegative real part, so the characteristics cannot be computed");

  return (
    <div className="lc-analysis-characteristics">
      <p>
        <strong>{analysis.stable ? tr("安定", "Stable") : tr("安定でない", "Unstable")}</strong>
        {tr(`（${analysis.stable ? condition : failed}）`, ` (${analysis.stable ? condition : failed})`)}
      </p>
      <p>
        {tr("極", "Poles")}: {formatPoles(analysis.poles)}
      </p>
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
      {kind === "step" && step && step.finalValue === 0 && <p className="lc-hint">{tr("定常値が 0 のため、立ち上がり時間などは求められません", "The final value is 0, so the rise time and the others cannot be computed")}</p>}
    </div>
  );
}

function TimeView({ tf, kind, title, tEnd, onTEnd }: { tf: TfView; kind: ResponseKind; title: string; tEnd: number; onTEnd: (tEnd: number) => void }) {
  const [tEndText, setTEndText] = useState(String(tEnd));
  const [hover, setHover] = useState<number>();
  const result = useComputed<TimeData>(JSON.stringify([tf.num, tf.den, tf.ts, kind, tEnd]), () => tfTime(tf, kind, tEnd));
  const tEndInvalid = !(isNumber(tEndText) && Number(tEndText) > 0);
  const response: TimeData | undefined = result.value;
  const y = response && orNaN(response.y);
  const tableStep = response ? (response.t.length - 1) / TIME_TABLE_ROWS : 1;
  // 分子と分母の次数が同じなら、インパルス応答の t = 0 にインパルス成分がある（グラフには描かない）
  const impulseWeight = kind === "impulse" && tf.num.length === tf.den.length ? tf.num[0] / tf.den[0] : 0;

  return (
    <>
      <div className="lc-analysis-controls">
        <label className="lc-analysis-range">
          <span>{tr("時間 0 〜", "Time 0 to")}</span>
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
      {tEndInvalid && <p className="lc-error">{tr("時間の範囲には正の数を入れてください", "Enter a positive number for the time range")}</p>}
      {result.error && <p className="lc-error">{result.error}</p>}
      {response && y && (
        <>
          <p className="lc-analysis-readout">
            {hover === undefined
              ? tr("マウスを乗せると、その時刻での値を表示します", "Hover over the plot to show the values at that time")
              : `t = ${formatNumber(response.t[hover])} s　${tr("出力", "Output")} ${formatValue(y[hover])}${response.input ? `　${tr("入力", "Input")} ${formatValue(response.input[hover])}` : ""}`}
          </p>
          {Math.abs(impulseWeight) > 1e-12 && (
            <p className="lc-hint">
              {tr(
                `t = 0 に大きさ ${formatNumber(impulseWeight)} のインパルス成分があります（グラフには描いていません）`,
                `There is an impulse of size ${formatNumber(impulseWeight)} at t = 0 (not drawn in the plot)`,
              )}
            </p>
          )}
          {response.discrete && (
            <p className="lc-hint">
              {tr(
                `離散時間の系なので、サンプル（Ts = ${formatNumber(tf.ts ?? 0)} s おき）の値を結んで描いています`,
                `A discrete-time system: the plot connects the samples (every Ts = ${formatNumber(tf.ts ?? 0)} s)`,
              )}
            </p>
          )}
          <LinePlot
            title={title}
            x={response.t}
            xScale="linear"
            series={[
              ...(response.input ? [{ label: tr("入力 r(t)", "Input r(t)"), values: response.input, tone: "muted" as const }] : []),
              { label: tr("出力 y(t)", "Output y(t)"), values: y, tone: "primary" as const },
            ]}
            steps={GENERIC_STEPS}
            reference={0}
            hover={hover}
            onHover={setHover}
          />
          <p className="lc-hint lc-analysis-axis">{tr("時間 t [s]", "Time t [s]")}</p>
          <Characteristics analysis={response.analysis} kind={kind} discrete={response.discrete} />
          <details className="lc-analysis-table">
            <summary>{tr("数値の表", "Table of values")}</summary>
            <table>
              <thead>
                <tr>
                  <th>t [s]</th>
                  <th>{tr("出力 y(t)", "Output y(t)")}</th>
                  {response.input && <th>{tr("入力 r(t)", "Input r(t)")}</th>}
                </tr>
              </thead>
              <tbody>
                {[...new Set(Array.from({ length: TIME_TABLE_ROWS + 1 }, (_, row) => Math.round(row * tableStep)))].map((i) => (
                  <tr key={i}>
                    <td>{formatNumber(response.t[i])}</td>
                    <td>{formatValue(y[i])}</td>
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
const tableIndices = (count: number) => [...new Set(Array.from({ length: TIME_TABLE_ROWS + 1 }, (_, row) => Math.round((row * (count - 1)) / TIME_TABLE_ROWS)))];

// CSV で読み込んだ入力信号に対する応答。結果は 時刻・入力・出力 の 3 列の CSV で書き出す（保存先はダイアログで選ぶ）
function CsvView({
  tf,
  inputLabel,
  outputLabel,
  loaded,
  onLoad,
  file,
  folder,
}: {
  tf: TfView;
  inputLabel: string;
  outputLabel: string;
  loaded?: LoadedCsv;
  onLoad: (loaded: LoadedCsv) => void;
  file: DiagramFile;
  folder?: string;
}) {
  const fileInput = useRef<HTMLInputElement>(null);
  const [readError, setReadError] = useState<string>();
  const [hover, setHover] = useState<number>();
  const result = useComputed<(number | null)[]>(loaded && JSON.stringify([tf.num, tf.den, tf.ts, loaded.fileName, loaded.signal.t.length]), () =>
    tfSimulate(tf, loaded!.signal.t, loaded!.signal.u),
  );

  const read = async (source: File) => {
    try {
      onLoad({ fileName: source.name, signal: parseSignalCsv(await source.text()) });
      setReadError(undefined);
      setHover(undefined);
    } catch (error) {
      setReadError(tr(`${source.name} を読み込めません。${messageOf(error)}`, `Cannot read ${source.name}. ${messageOf(error)}`));
    }
  };

  const signal = loaded?.signal;
  const y = result.value && orNaN(result.value);
  // 列の名前: CSV に見出しがあればそれを使い、なければ図の信号名（Y(s) → Y(t)）
  const timeName = signal?.header?.time || "t";
  const inputName = signal?.header?.value || timeSignalName(inputLabel);
  const outputName = timeSignalName(outputLabel);

  const exportCsv = async () => {
    if (!loaded || !y) return;
    const csv = formatCsv([
      { name: timeName, values: loaded.signal.t },
      { name: inputName, values: loaded.signal.u },
      { name: outputName, values: y },
    ]);
    try {
      await exportFile(csv, `${baseName(loaded.fileName)}-response.csv`, file, folder);
    } catch (error) {
      setReadError(messageOf(error));
    }
  };

  return (
    <>
      <div className="lc-analysis-controls">
        <button type="button" onClick={() => fileInput.current?.click()}>
          <IconUpload />
          {tr("CSV を読み込む", "Load CSV")}
        </button>
        <input
          ref={fileInput}
          type="file"
          accept=".csv,.tsv,.txt,text/csv,text/plain"
          hidden
          onChange={(event) => {
            const source = event.currentTarget.files?.[0];
            event.currentTarget.value = "";
            if (source) void read(source);
          }}
        />
        {signal && loaded && (
          <span className="lc-hint">
            {loaded.fileName}
            {tr(
              `（${signal.t.length.toLocaleString()} 点、t = ${formatNumber(signal.t[0])} 〜 ${formatNumber(signal.t[signal.t.length - 1])} s）`,
              ` (${signal.t.length.toLocaleString()} points, t = ${formatNumber(signal.t[0])} to ${formatNumber(signal.t[signal.t.length - 1])} s)`,
            )}
          </span>
        )}
        {y && (
          <button type="button" className="lc-accent-button" onClick={() => void exportCsv()}>
            <IconDownload />
            {tr("出力を CSV で書き出す", "Export the output as CSV")}
          </button>
        )}
      </div>
      <p className="lc-hint">
        {tr(
          "1 列目に時刻 t [s]、2 列目に入力の値を並べた CSV（1 行目は見出しでもよい）を読み込み、選んでいる伝達関数に通した出力を計算します。" +
            "サンプルの間は直線でつなぎ、最初の時刻では静止している（初期値 0）とします。書き出す CSV は時刻・入力・出力の 3 列です",
          "Load a CSV with the time t [s] in the 1st column and the input in the 2nd (the 1st row may be a header), and compute the output of the selected transfer function. " +
            "The input is linear between samples, and the system is at rest (zero initial state) at the first time. The exported CSV has 3 columns: time, input and output",
        )}
      </p>
      {readError && <p className="lc-error">{readError}</p>}
      {result.error && <p className="lc-error">{result.error}</p>}
      {signal && y && (
        <>
          <p className="lc-analysis-readout">
            {hover === undefined
              ? tr("マウスを乗せると、その時刻での値を表示します", "Hover over the plot to show the values at that time")
              : `t = ${formatNumber(signal.t[hover])} s　${tr("出力", "Output")} ${formatValue(y[hover])}　${tr("入力", "Input")} ${formatValue(signal.u[hover])}`}
          </p>
          <LinePlot
            title={tr("CSV の入力に対する応答", "Response to the CSV input")}
            x={signal.t}
            xScale="linear"
            series={[
              { label: `${tr("入力", "Input")} ${inputName}`, values: signal.u, tone: "muted" },
              { label: `${tr("出力", "Output")} ${outputName}`, values: y, tone: "primary" },
            ]}
            steps={GENERIC_STEPS}
            reference={0}
            hover={hover}
            onHover={setHover}
          />
          <p className="lc-hint lc-analysis-axis">{tr("時間 t [s]", "Time t [s]")}</p>
          <details className="lc-analysis-table">
            <summary>{tr("数値の表", "Table of values")}</summary>
            <table>
              <thead>
                <tr>
                  <th>t [s]</th>
                  <th>
                    {tr("出力", "Output")} {outputName}
                  </th>
                  <th>
                    {tr("入力", "Input")} {inputName}
                  </th>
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

// 言語の文を、前の文の実行が終わってから実行する（スライドバーを動かしている間は、最後の値だけを送る）
function useSerialEval(onEval: (code: string) => Promise<string | undefined>) {
  const busy = useRef(false);
  const next = useRef<string>(undefined);
  const [error, setError] = useState<string>();
  const send = (code: string) => {
    if (busy.current) {
      next.current = code;
      return;
    }
    busy.current = true;
    void onEval(code).then((message) => {
      setError(message);
      busy.current = false;
      const queued = next.current;
      next.current = undefined;
      if (queued !== undefined) send(queued);
    });
  };
  return { send, error };
}

// 式の変数の入力欄とスライドバー。値はワークスペースの変数に書き込む
function Variables({ variables, onEval }: { variables: DiagramVariable[]; onEval: (code: string) => Promise<string | undefined> }) {
  // 入力中の文字列。確定（フォーカスが外れる・Enter）までは書き込まない
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  // Esc で取り消したときは、続くフォーカスの外れで確定しない
  const cancelled = useRef<string | undefined>(undefined);
  const { send, error } = useSerialEval(onEval);

  const setDraft = (name: string, text: string | undefined) =>
    setDrafts((prev) => {
      const next = { ...prev };
      if (text === undefined) delete next[name];
      else next[name] = text;
      return next;
    });
  const assign = (name: string, value: number) => send(`${name} = ${value};`);
  const commit = (name: string) => {
    const text = drafts[name];
    setDraft(name, undefined);
    if (text !== undefined && isNumber(text)) assign(name, Number(text));
  };
  const invalid = variables.filter((v) => drafts[v.name] !== undefined && !isNumber(drafts[v.name]));

  return (
    <div className="lc-analysis-params">
      {variables.map((v) => (
        <div key={v.name} className="lc-analysis-param">
          <label className="lc-analysis-param-value">
            <MathLabel text={v.name} size={15} />
            <span>=</span>
            <input
              inputMode="decimal"
              placeholder={tr("未定義", "undefined")}
              value={drafts[v.name] ?? (v.value === null ? "" : String(v.value))}
              aria-invalid={invalid.includes(v)}
              onChange={(event) => setDraft(v.name, event.currentTarget.value)}
              onBlur={() => {
                if (cancelled.current === v.name) {
                  cancelled.current = undefined;
                  return;
                }
                commit(v.name);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") event.currentTarget.blur();
                if (event.key === "Escape") {
                  cancelled.current = v.name;
                  setDraft(v.name, undefined);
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
            value={toSliderPosition(v.value !== null && v.value > 0 ? v.value : 1)}
            disabled={v.value === null || v.value <= 0}
            aria-label={tr(`${v.name} のスライドバー`, `Slider for ${v.name}`)}
            title={v.value === null || v.value <= 0 ? tr("正の値のときだけ使えます（数値で入力してください）", "Only for positive values (type the number instead)") : tr("0.001〜1000（対数目盛り）", "0.001 to 1000 (log scale)")}
            onChange={(event) => {
              setDraft(v.name, undefined);
              assign(v.name, Number(fromSliderPosition(Number(event.currentTarget.value))));
            }}
          />
        </div>
      ))}
      <p className="lc-hint lc-analysis-slider-hint">
        {tr(
          "値はワークスペースの変数に書き込みます（コンソールで代入したのと同じ）。スライドバーは 0.001〜1000 の対数目盛り。0 や負の値は数値で入力してください",
          "Values are written to workspace variables (the same as assigning in the console). The sliders use a log scale from 0.001 to 1000. Type 0 or negative values as numbers",
        )}
      </p>
      {invalid.length > 0 && <p className="lc-error">{tr("変数には数値を入れてください", "Enter numbers for the variables")}</p>}
      {error && <p className="lc-error">{error}</p>}
    </div>
  );
}

type Props = {
  // 伝達関数パネルの数値の形（なければ計算中）
  numeric?: NumericView;
  ratio: string; // 例: \frac{Y(s)}{R(s)}
  // 選んでいる入力・出力の信号名（例: R(s)、Y(s)）。CSV の列の名前に使う
  inputLabel: string;
  outputLabel: string;
  // 言語の文を黙って実行する（変数の値を書き込む）。エラーがあればその文を返す
  onEval: (code: string) => Promise<string | undefined>;
  // CSV の書き出しのダイアログを開く場所
  file: DiagramFile;
  folder?: string;
};

export function AnalysisPanel({ numeric, ratio, inputLabel, outputLabel, onEval, file, folder }: Props) {
  useLang();
  const TABS = tabs();
  const [tab, setTab] = useState<Tab>("bode");
  // タブを切り替えても保つ: ボード線図の角周波数の範囲（10 のべき乗の指数）と、時間応答の終わりの時刻
  const [range, setRange] = useState<DecadeRange>({ min: -2, max: 3 });
  const [tEnd, setTEnd] = useState(10);
  const [csv, setCsv] = useState<LoadedCsv>();
  // グラフの幅はパネルの中身の幅に合わせる（スマホの画面ではパネルが画面の幅になる）
  const panel = useRef<HTMLDivElement>(null);
  const plotWidth = usePlotWidth(panel);
  const current = TABS.find((t) => t.id === tab)!;
  const tf = numeric?.tf ?? undefined;

  return (
    <PlotWidthContext value={plotWidth}>
      <div ref={panel} className="lc-panel lc-analysis">
        <div className="lc-analysis-header">
          <h2 className="lc-panel-title">
            {tr("応答", "Response")} <Tex tex={ratio} size={14} />
          </h2>
        </div>

        <div className="lc-tabs" role="tablist">
          {TABS.map((t) => (
            <button key={t.id} type="button" role="tab" aria-selected={t.id === tab} className="lc-tab" onClick={() => setTab(t.id)}>
              {t.label}
            </button>
          ))}
        </div>

        {numeric && numeric.variables.length > 0 && <Variables variables={numeric.variables} onEval={onEval} />}

        {!numeric && <p className="lc-hint">{tr("計算しています…", "Computing…")}</p>}
        {numeric?.problems.map((problem, i) => (
          <p key={i} className="lc-error">
            {tr("ブロック", "Block")} <MathLabel text={problem.symbol} size={14} />: {problem.message}
          </p>
        ))}
        {numeric?.error && <p className="lc-error">{numeric.error}</p>}

        {tf &&
          (tab === "bode" ? (
            <BodeView tf={tf} range={range} setRange={setRange} />
          ) : tab === "nyquist" ? (
            <NyquistView tf={tf} range={range} setRange={setRange} />
          ) : tab === "csv" ? (
            <CsvView tf={tf} inputLabel={inputLabel} outputLabel={outputLabel} loaded={csv} onLoad={setCsv} file={file} folder={folder} />
          ) : (
            <TimeView key={tab} tf={tf} kind={tab} title={tr(current.label, `${current.label} response`)} tEnd={tEnd} onTEnd={setTEnd} />
          ))}
      </div>
    </PlotWidthContext>
  );
}

// 伝達関数を求められないときに、応答パネルの代わりに出す
export function AnalysisUnavailable() {
  useLang();
  return (
    <div className="lc-panel lc-analysis">
      <h2 className="lc-panel-title">{tr("応答", "Response")}</h2>
      <p className="lc-hint">
        {tr(
          "伝達関数を求められないため、応答を表示できません。「伝達関数」のタブで入力と出力を選び、図を直すと表示します",
          "The response cannot be shown because the transfer function cannot be computed. Select the input and output in the Transfer function tab and fix the diagram",
        )}
      </p>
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

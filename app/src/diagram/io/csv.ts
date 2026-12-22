// 入力信号の CSV の読み込みと、応答の CSV の書き出し。
// 読み込む CSV: 1 列目が時刻 t [s]、2 列目が入力の値。3 列目以降は使わない。
//   1 行目は見出しでもよい。区切りはカンマかタブ。空行と # で始まる行は読み飛ばす

export type Signal = {
  // 見出しの行があれば、その 1 列目と 2 列目の名前
  header?: { time: string; value: string };
  t: number[];
  u: number[];
};

function unquote(cell: string): string {
  const trimmed = cell.trim();
  return trimmed.length >= 2 && trimmed.startsWith('"') && trimmed.endsWith('"')
    ? trimmed.slice(1, -1).replace(/""/g, '"')
    : trimmed;
}

const toNumber = (cell: string) => (cell === "" ? NaN : Number(cell));

export function parseSignalCsv(text: string): Signal {
  let header: Signal["header"];
  const t: number[] = [];
  const u: number[] = [];

  const lines = text.replace(/^﻿/, "").split(/\r\n|\r|\n/);
  lines.forEach((raw, index) => {
    const line = raw.trim();
    if (line === "" || line.startsWith("#")) return;
    const at = `${index + 1} 行目`;
    const cells = line.split(line.includes("\t") ? "\t" : ",").map(unquote);
    if (cells.length < 2) throw new Error(`${at}: 2 列目（入力の値）がありません`);
    const [time, value] = [toNumber(cells[0]), toNumber(cells[1])];

    if (!Number.isFinite(time) || !Number.isFinite(value)) {
      // 最初の行だけは見出しとみなす
      if (t.length === 0 && !header) {
        header = { time: cells[0], value: cells[1] };
        return;
      }
      const bad = Number.isFinite(time) ? cells[1] : cells[0];
      throw new Error(`${at}: 「${bad}」を数値として読めません`);
    }
    if (t.length > 0 && time <= t[t.length - 1]) throw new Error(`${at}: 時刻が前の行より大きくありません（時刻は増える順に並べてください）`);
    t.push(time);
    u.push(value);
  });

  if (t.length < 2) throw new Error("数値の行が 2 行以上必要です");
  return { header, t, u };
}

// 伝達関数の信号名を時間領域の名前にする（例: Y(s) → Y(t)）
export const timeSignalName = (label: string) => label.replace(/\(\s*s\s*\)$/, "(t)");

const quote = (cell: string) => (/[",\n\r]/.test(cell) ? `"${cell.replace(/"/g, '""')}"` : cell);

// 有効数字 12 桁（計算誤差の桁を出さない）。求められない値は空欄
const formatCell = (v: number) => (Number.isFinite(v) ? String(Number(v.toPrecision(12))) : "");

// 1 行目を見出し、2 行目以降を各列の値にした CSV
export function formatCsv(columns: { name: string; values: readonly number[] }[]): string {
  const rows = (columns[0]?.values ?? []).map((_, i) => columns.map((c) => formatCell(c.values[i])).join(","));
  return [columns.map((c) => quote(c.name)).join(","), ...rows].join("\n") + "\n";
}

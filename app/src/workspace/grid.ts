// 行列エディタの、画面に依存しない処理（表の貼り付けとコピー、代入の文の組み立て）。
import { tr } from "../i18n";

/** タブ区切り・改行区切りの文字（Excel からの貼り付け）を、行ごとの値にする */
export function parseTsv(text: string): string[][] {
  const lines = text.replace(/\r\n?/g, "\n").replace(/\n$/, "").split("\n");
  return lines.map((line) => line.split("\t").map((cell) => cell.trim()));
}

/** 行ごとの値を、タブ区切りの文字にする（Excel に貼れる） */
export function toTsv(rows: readonly (readonly string[])[]): string {
  return rows.map((row) => row.join("\t")).join("\n");
}

// 数値として書ける値か（1.5、-2e3、Inf、NaN、1+2i、3i など）
const NUMBER = /^[+-]?((\d+\.?\d*|\.\d+)([eE][+-]?\d+)?|Inf|inf|NaN|nan)([+-]((\d+\.?\d*|\.\d+)([eE][+-]?\d+)?|Inf|inf)?[ij])?$|^[+-]?((\d+\.?\d*|\.\d+)([eE][+-]?\d+)?)?[ij]$/;

// 「1 + 2i」の符号の前後の空白だけを詰める（「1 2」は 2 つの値なので詰めない）
function compact(text: string): string {
  return text.trim().replace(/\s*([+-])\s*/g, "$1");
}

export function isNumberText(text: string): boolean {
  return NUMBER.test(compact(text));
}

/**
 * 貼り付けた値を代入する文。r、c は 0 始まりの左上の位置。数値でない値があればエラーの文を返す
 */
export function pasteStatement(name: string, r: number, c: number, rows: readonly (readonly string[])[]): { code: string } | { error: string } {
  const width = Math.max(...rows.map((row) => row.length));
  const cells = rows.map((row) => [...row, ...Array<string>(width - row.length).fill("0")].map((cell) => (cell === "" ? "0" : cell)));
  const bad = cells.flat().find((cell) => !isNumberText(cell));
  if (bad !== undefined) return { error: tr(`「${bad}」は数値として貼り付けられません。`, `"${bad}" cannot be pasted as a number.`) };
  const literal = `[${cells.map((row) => row.map(compact).join(" ")).join("; ")}]`;
  const rowRange = rows.length === 1 ? `${r + 1}` : `${r + 1}:${r + rows.length}`;
  const colRange = width === 1 ? `${c + 1}` : `${c + 1}:${c + width}`;
  return { code: `${name}(${rowRange}, ${colRange}) = ${literal};` };
}

/** 1 つのセルに値を入れる文（r、c は 0 始まり） */
export function cellStatement(name: string, r: number, c: number, text: string): string {
  const value = text.trim() === "" ? "0" : text.trim();
  return `${name}(${r + 1}, ${c + 1}) = ${value};`;
}

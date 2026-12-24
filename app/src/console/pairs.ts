// コンソールの入力で、かっこと引用符を組で入れる・消す（画面に依存しない処理）。
// 「'」は転置にも使うので、値の後ろ（A'、(A + B)'）と文字列・コメントの中では組にしない。

import { scan, startsString } from "./complete";

/** from〜to を insert に置き換え、start〜end を選ぶ */
export type PairEdit = { from: number; to: number; insert: string; start: number; end: number };

const CLOSER: Record<string, string> = { "(": ")", "[": "]", "{": "}" };
const OPENER: Record<string, string> = { ")": "(", "]": "[", "}": "{" };
const isQuote = (key: string) => key === "'" || key === '"';

// 後ろにこれらが続く（か何もない）ときだけ、閉じる方も入れる（語の前に「(」を足すときは入れない）
const roomAfter = (next: string | undefined) => next === undefined || /[\s)\]},;]/.test(next);

const count = (text: string, c: string) => text.split(c).length - 1;

/** key を打ったときの編集。ふつうに 1 文字を入れる（消す）なら undefined */
export function pairKey(text: string, start: number, end: number, key: string): PairEdit | undefined {
  const next: string | undefined = text[end];
  const move = { from: start, to: start, insert: "", start: start + 1, end: start + 1 };
  const before = scan(text.slice(0, start));
  const plain = before.comment || before.quote !== undefined;

  if (key === "Backspace") {
    if (start !== end || start === 0 || next === undefined) return undefined;
    const prev = text[start - 1];
    // 空の組の中なら、両方を消す
    const empty = CLOSER[prev] === next || (isQuote(prev) && prev === next && before.quote === prev && before.string === "");
    return empty ? { from: start - 1, to: start + 1, insert: "", start: start - 1, end: start - 1 } : undefined;
  }

  const closer = CLOSER[key] ?? (isQuote(key) ? key : undefined);
  if (start !== end) {
    // 選んだ範囲を囲む
    if (!closer || plain) return undefined;
    return { from: start, to: end, insert: key + text.slice(start, end) + closer, start: start + 1, end: end + 1 };
  }
  // 閉じる引用符・かっこの上で同じものを打ったら、その後ろへ進む
  if (isQuote(key) && before.quote === key && next === key) return move;
  if (plain) return undefined;
  if (OPENER[key] && next === key && count(text, OPENER[key]) <= count(text, key)) return move;
  if (!closer || !roomAfter(next) || (key === "'" && !startsString(before.prev))) return undefined;
  return { from: start, to: start, insert: key + closer, start: start + 1, end: start + 1 };
}

/** ↑ で履歴を探すときの始まりの文字。カーソルの後ろが閉じるかっこ・引用符だけなら除く（「plot(」と打つと「plot()」になるため） */
export function historyPrefix(text: string, caret: number): string {
  return /^[)\]}'"]+$/.test(text.slice(caret)) ? text.slice(0, caret) : text;
}

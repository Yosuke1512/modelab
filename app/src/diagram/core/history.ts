// 元に戻す／やり直すの履歴。状態は不変オブジェクトとして扱い、同一参照なら「変化なし」とみなす。

export type History<T> = {
  past: T[];
  present: T;
  future: T[];
  // begin〜end の間だけ設定される。この間の編集は、ここからの 1 回の編集として履歴に積む
  batchBase?: T;
};

export const createHistory = <T>(present: T): History<T> => ({ past: [], present, future: [] });

export function apply<T>(history: History<T>, next: T): History<T> {
  if (next === history.present) return history;
  if (history.batchBase !== undefined) return { ...history, present: next };
  return { past: [...history.past, history.present], present: next, future: [] };
}

// ドラッグなど、連続した編集を 1 回分にまとめたいときに begin と end で囲む
export function begin<T>(history: History<T>): History<T> {
  if (history.batchBase !== undefined) return history;
  return { ...history, batchBase: history.present };
}

export function end<T>(history: History<T>): History<T> {
  const { batchBase, ...rest } = history;
  if (batchBase === undefined) return history;
  if (batchBase === history.present) return rest;
  return { past: [...history.past, batchBase], present: history.present, future: [] };
}

export function undo<T>(history: History<T>): History<T> {
  if (history.batchBase !== undefined || history.past.length === 0) return history;
  return {
    past: history.past.slice(0, -1),
    present: history.past[history.past.length - 1],
    future: [history.present, ...history.future],
  };
}

export function redo<T>(history: History<T>): History<T> {
  if (history.batchBase !== undefined || history.future.length === 0) return history;
  return {
    past: [...history.past, history.present],
    present: history.future[0],
    future: history.future.slice(1),
  };
}

// 履歴のすべての状態に同じ編集をする（履歴には積まない）。外から届いた変更を、元に戻すの対象にしないときに使う。
// 編集の結果、隣と同じ（isSame）になった状態は、押しても何も変わらない「元に戻す」になるので除く
export function rewrite<T>(history: History<T>, edit: (state: T) => T, isSame: (a: T, b: T) => boolean): History<T> {
  const present = edit(history.present);
  const past = history.past.map(edit);
  const future = history.future.map(edit);
  const { batchBase } = history;
  const base = batchBase === undefined ? undefined : batchBase === history.present ? present : edit(batchBase);
  if (
    present === history.present &&
    base === batchBase &&
    past.every((state, i) => state === history.past[i]) &&
    future.every((state, i) => state === history.future[i])
  ) {
    return history;
  }
  const pastEnd = base ?? present;
  return {
    past: past.filter((state, i) => !isSame(state, i + 1 < past.length ? past[i + 1] : pastEnd)),
    present,
    future: future.filter((state, i) => !isSame(state, i > 0 ? future[i - 1] : present)),
    ...(base === undefined ? {} : { batchBase: base }),
  };
}

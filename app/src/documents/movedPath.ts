import { samePath } from "../backend";

/** ファイルかフォルダを移したあとの、path の新しいパス。関係がなければ undefined。moves は移した順の（元、先） */
export function movedPath(path: string, moves: readonly (readonly [from: string, to: string])[]): string | undefined {
  let now = path;
  for (const [from, to] of moves) {
    if (samePath(now, from)) now = to;
    else if (/[\\/]/.test(now[from.length] ?? "") && samePath(now.slice(0, from.length), from)) now = to + now.slice(from.length);
  }
  return now === path ? undefined : now;
}

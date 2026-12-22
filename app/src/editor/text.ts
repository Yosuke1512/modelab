// スクリプトエディタの、画面に依存しない処理（セクション、字下げ、実行のしかた）。

/** %% で始まる行（セクションの区切り）か */
export function isSectionHeader(line: string): boolean {
  return /^\s*%%(\s|$)/.test(line);
}

/** カーソルのある行（0 始まり）を含むセクションの、始めの行と終わりの行（どちらも含む） */
export function sectionAt(lines: readonly string[], cursorLine: number): { start: number; end: number; title: string } {
  let start = 0;
  for (let i = cursorLine; i >= 0; i--) {
    if (isSectionHeader(lines[i])) {
      start = i;
      break;
    }
  }
  let end = lines.length - 1;
  for (let i = cursorLine + 1; i < lines.length; i++) {
    if (isSectionHeader(lines[i])) {
      end = i - 1;
      break;
    }
  }
  const title = isSectionHeader(lines[start]) ? lines[start].replace(/^\s*%%\s*/, "").trim() : "";
  return { start, end, title };
}

const OPENERS = /^(if|for|while|switch|try|function|parfor)\b/;
const MIDDLES = /^(else|elseif|case|otherwise|catch)\b/;
const CLOSERS = /^(end|endfunction|endif|endfor|endwhile)\b/;

// コメントと文字列を除いた、行の中身
function code(line: string): string {
  let out = "";
  let quote: string | null = null;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quote) {
      if (c === quote) quote = null;
      continue;
    }
    if (c === "%") break;
    // ' は、直前が値の終わり（英数字・閉じかっこ・'）なら転置
    if (c === '"' || (c === "'" && !/[\w)\]}'.]/.test(line[i - 1] ?? ""))) {
      quote = c;
      continue;
    }
    out += c;
  }
  return out.trim();
}

// 1 行の中でブロックが開いて閉じているか（if x, y = 1; end など）
function closesOnSameLine(text: string): boolean {
  return /[,;]\s*end\s*;?$/.test(text) || /\bend\s*;?$/.test(text.replace(/\(.*\)/g, ""));
}

/**
 * 次の行の字下げの深さ（単位の数）。prevLine は直前の空でない行、prevDepth はその行の深さ、
 * textAfter は字下げを決める行の、カーソルより後ろの文字
 */
export function indentDepth(prevLine: string, prevDepth: number, textAfter: string): number {
  const prev = code(prevLine);
  let depth = prevDepth;
  if ((OPENERS.test(prev) && !closesOnSameLine(prev)) || MIDDLES.test(prev)) depth++;
  const after = textAfter.trim();
  if (CLOSERS.test(after) || MIDDLES.test(after)) depth--;
  // case の直後は、switch の中の 1 段深いところ
  return Math.max(0, depth);
}

/** F5 で実行するときの入力。現在のフォルダのファイルなら名前で、ほかは run で呼ぶ */
export function runCommand(path: string, cwd: string, sameDir: (a: string, b: string) => boolean): string {
  const name = path.split(/[\\/]/).pop() ?? path;
  const dir = path.slice(0, path.length - name.length).replace(/[\\/]$/, "");
  const stem = name.replace(/\.m$/i, "");
  if (sameDir(dir, cwd) && /^[A-Za-z]\w*$/.test(stem)) return stem;
  return `run('${path.replace(/'/g, "''")}')`;
}

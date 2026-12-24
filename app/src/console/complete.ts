// コンソールの Tab の補完で、カーソルの前の文字から何を補うかを決める（Linux のシェルに近い形）。
// - コマンド形式の引数（cd Doc、open se）と、文字列の中（load('da）は、ファイルやフォルダの名前を補う
//   （cd・addpath・rmpath はフォルダだけ）
// - それ以外は、関数・変数・スクリプトの名前を補う

export type CompletionContext =
  // name: 補う名前の始まり
  | { kind: "name"; prefix: string }
  // token: 補うパスの始まり（~/ や ../ を含んでよい）。dirsOnly: フォルダだけを出す
  | { kind: "path"; token: string; dirsOnly: boolean };

// 引数にフォルダだけをとるコマンド
const DIR_COMMANDS = new Set(["cd", "addpath", "rmpath"]);
// 引数に関数や変数の名前をとるコマンド（ファイルではなく名前を補う）
const NAME_COMMANDS = new Set(["help", "doc", "clear", "exist"]);

// 文のキーワード。後ろに続くのは式なので、コマンド形式とは読まない（if x、for k）
const KEYWORDS = new Set(["if", "elseif", "else", "for", "while", "switch", "case", "otherwise", "try", "catch", "function", "return", "break", "continue", "end"]);

/** 「'」が文字列の始まりか（直前が値の終わりなら転置） */
export const startsString = (prev: string | undefined) => prev === undefined || !/[\w)\]}.'"]/.test(prev);

export type Scan = {
  // 今の文（最後の ; , 改行の後ろ。文字列とかっこの中の ; , は除く）
  statement: string;
  // カーソルが文字列の中なら、その中身と引用符
  string?: string;
  quote?: string;
  comment: boolean;
  // カーソルの直前の文字（空白は " "、文の始まりは undefined）
  prev: string | undefined;
};

/** カーソルの前の文字（before）を読み、カーソルが文字列・コメントの中かなどを調べる */
export function scan(before: string): Scan {
  let start = 0;
  let quote: string | undefined;
  let quoteStart = 0;
  let depth = 0;
  let prev: string | undefined;
  for (let i = 0; i < before.length; i++) {
    const c = before[i];
    // 文字列は行をまたがない
    if (c === "\n") quote = undefined;
    if (quote) {
      if (c === quote) {
        // 「''」は文字列の中の「'」
        if (before[i + 1] === quote) i++;
        else quote = undefined;
      }
      prev = c;
      continue;
    }
    if (c === "%") {
      const newline = before.indexOf("\n", i);
      if (newline < 0) return { statement: before.slice(start), comment: true, prev };
      i = newline - 1;
      continue;
    }
    if ((c === "'" && startsString(prev)) || c === '"') {
      quote = c;
      quoteStart = i + 1;
    } else if ("([{".includes(c)) depth++;
    else if (")]}".includes(c)) depth = Math.max(0, depth - 1);
    else if (c === "\n" || ((c === ";" || c === ",") && depth === 0)) start = i + 1;
    // 空白の後ろの「'」は文字列の始まり（disp 'a b'、[a 'b']）
    prev = c === " " || c === "\t" ? (prev === undefined ? undefined : " ") : c;
  }
  return { statement: before.slice(start), string: quote ? before.slice(quoteStart) : undefined, quote, comment: false, prev };
}

/** カーソルの前の文字（before）から、何を補うか。補えなければ undefined */
export function completionContext(before: string): CompletionContext | undefined {
  const { statement, string, comment } = scan(before);
  if (comment) return undefined;
  const command = /^\s*([A-Za-z]\w*)\s+(.*)$/s.exec(statement);
  // コマンド形式（名前・空白のあとが「=」「(」や「演算子と空白」でない）
  // mv の * は、演算子ではなくファイル名のパターン
  const isOperator = command !== null && command[1] !== "mv" && /^[-+*/^<>=~&|.]+\s/.test(command[2]);
  const isCommand = command !== null && !KEYWORDS.has(command[1]) && !/^(=(?!=)|\()/.test(command[2]) && !isOperator;
  const dirsOnly = isCommand && DIR_COMMANDS.has(command[1]);
  if (string !== undefined) return { kind: "path", token: string, dirsOnly };
  if (isCommand) {
    // 引数のうち、カーソルのある語（空白の後ろ）
    const token = /[^\s]*$/.exec(command[2])?.[0] ?? "";
    if (NAME_COMMANDS.has(command[1])) return /^[A-Za-z_]\w*$/.test(token) ? { kind: "name", prefix: token } : undefined;
    return { kind: "path", token, dirsOnly };
  }
  const prefix = /[A-Za-z_]\w*$/.exec(before)?.[0];
  return prefix ? { kind: "name", prefix } : undefined;
}

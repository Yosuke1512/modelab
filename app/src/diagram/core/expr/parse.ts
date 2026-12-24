// ブロックの式（例: K/(s(s+1))、2s+1、\frac{\omega_n^2}{s^2+2\zeta\omega_n s+\omega_n^2}）のパーサー。
//
// 文法（暗黙の掛け算を許す。掛け算・割り算は左結合で、"1/2s" は (1/2)s と読む）:
//   sum     := product (("+" | "-") product)*
//   product := unary (("*" | "/" | \cdot)? unary)*
//   unary   := ("+" | "-") unary | power
//   power   := atom ("^" unary)?
//   atom    := number | identifier | "(" sum ")" | "{" sum "}" | \frac{sum}{sum}
// 変数は 1 文字か TeX のコマンド（\omega など）で、添字を 1 つ付けられる（T_1, K_p, \omega_n, T_{12}）。
// 複数文字の変数は使えない（"Ts" は T と s の積）。
import { tr } from "../../../i18n";

export type Expr =
  | { type: "num"; value: string }
  | { type: "sym"; name: string } // 正規化した名前（例: "T_12", "\omega_n"）
  | { type: "add"; args: Expr[] }
  | { type: "mul"; args: Expr[] }
  | { type: "div"; num: Expr; den: Expr }
  | { type: "pow"; base: Expr; exp: Expr }
  | { type: "neg"; arg: Expr };

export class ExprError extends Error {
  constructor(
    message: string,
    readonly index: number,
  ) {
    super(message);
  }
}

type Token =
  | { kind: "num"; text: string; index: number }
  | { kind: "ident"; name: string; index: number }
  | { kind: "op"; text: "+" | "-" | "*" | "/" | "^" | "(" | ")" | "{" | "}" | "frac"; index: number }
  | { kind: "end"; index: number };

const IDENT = /^(\\[A-Za-z]+|[A-Za-z])(?:_(?:\{([A-Za-z0-9]+)\}|(\d+)|([A-Za-z])))?/;
const NUMBER = /^(\d+(?:\.\d*)?|\.\d+)/;

function tokenize(text: string): Token[] {
  const tokens: Token[] = [];
  let i = 0;
  while (i < text.length) {
    const rest = text.slice(i);
    if (/^\s/.test(rest)) {
      i++;
      continue;
    }
    const num = NUMBER.exec(rest);
    if (num) {
      tokens.push({ kind: "num", text: num[1], index: i });
      i += num[0].length;
      continue;
    }
    if (rest.startsWith("\\frac")) {
      tokens.push({ kind: "op", text: "frac", index: i });
      i += 5;
      continue;
    }
    if (rest.startsWith("\\cdot")) {
      tokens.push({ kind: "op", text: "*", index: i });
      i += 5;
      continue;
    }
    const ident = IDENT.exec(rest);
    if (ident) {
      const sub = ident[2] ?? ident[3] ?? ident[4];
      tokens.push({ kind: "ident", name: sub ? `${ident[1]}_${sub}` : ident[1], index: i });
      i += ident[0].length;
      continue;
    }
    const c = text[i];
    if ("+-*/^(){}".includes(c)) {
      tokens.push({ kind: "op", text: c as "+", index: i });
      i++;
      continue;
    }
    throw new ExprError(tr(`使えない文字「${c}」があります`, `Invalid character "${c}"`), i);
  }
  tokens.push({ kind: "end", index: text.length });
  return tokens;
}

const flatten = (type: "add" | "mul", args: Expr[]): Expr[] =>
  args.flatMap((arg) => (arg.type === type ? arg.args : [arg]));

export function parseExpr(text: string): Expr {
  const tokens = tokenize(text);
  let pos = 0;
  const peek = () => tokens[pos];
  const isOp = (t: Token, ...ops: string[]) => t.kind === "op" && ops.includes(t.text);
  const expect = (op: string, what: string) => {
    const t = peek();
    if (!isOp(t, op)) throw new ExprError(tr(`${what}がありません`, `Missing ${what}`), t.index);
    pos++;
  };
  // 暗黙の掛け算になる（次の因子が始まる）トークンか
  const startsAtom = (t: Token) => t.kind === "num" || t.kind === "ident" || isOp(t, "(", "{", "frac");

  function sum(): Expr {
    const args = [product()];
    while (isOp(peek(), "+", "-")) {
      const minus = isOp(tokens[pos++], "-");
      const term = product();
      args.push(minus ? { type: "neg", arg: term } : term);
    }
    return args.length === 1 ? args[0] : { type: "add", args: flatten("add", args) };
  }

  function product(): Expr {
    let acc = unary();
    for (;;) {
      const t = peek();
      if (isOp(t, "*")) {
        pos++;
        acc = { type: "mul", args: flatten("mul", [acc, unary()]) };
      } else if (isOp(t, "/")) {
        pos++;
        acc = { type: "div", num: acc, den: unary() };
      } else if (startsAtom(t)) {
        acc = { type: "mul", args: flatten("mul", [acc, unary()]) };
      } else {
        return acc;
      }
    }
  }

  function unary(): Expr {
    const t = peek();
    if (isOp(t, "-")) {
      pos++;
      return { type: "neg", arg: unary() };
    }
    if (isOp(t, "+")) {
      pos++;
      return unary();
    }
    return power();
  }

  function power(): Expr {
    const base = atom();
    if (!isOp(peek(), "^")) return base;
    pos++;
    return { type: "pow", base, exp: unary() };
  }

  function atom(): Expr {
    const t = tokens[pos++];
    if (t.kind === "num") return { type: "num", value: t.text };
    if (t.kind === "ident") return { type: "sym", name: t.name };
    if (isOp(t, "(")) {
      const inner = sum();
      expect(")", tr("閉じ括弧「)」", 'closing ")"'));
      return inner;
    }
    if (isOp(t, "{")) {
      const inner = sum();
      expect("}", tr("閉じ括弧「}」", 'closing "}"'));
      return inner;
    }
    if (isOp(t, "frac")) {
      expect("{", tr("\\frac の分子の「{」", '"{" of the \\frac numerator'));
      const num = sum();
      expect("}", tr("\\frac の分子の「}」", '"}" of the \\frac numerator'));
      expect("{", tr("\\frac の分母の「{」", '"{" of the \\frac denominator'));
      const den = sum();
      expect("}", tr("\\frac の分母の「}」", '"}" of the \\frac denominator'));
      return { type: "div", num, den };
    }
    throw new ExprError(t.kind === "end" ? tr("式が途中で終わっています", "The expression ends too early") : tr("ここに式が必要です", "An expression is needed here"), t.index);
  }

  const expr = sum();
  const rest = peek();
  if (rest.kind !== "end") throw new ExprError(tr("余分な文字があります", "Unexpected extra characters"), rest.index);
  return expr;
}

// 1 つの変数だけからなる文字列なら、その正規化した名前（例: "K_{p}" → "K_p"）
export function asIdentifier(text: string): string | undefined {
  try {
    const expr = parseExpr(text);
    return expr.type === "sym" ? expr.name : undefined;
  } catch {
    return undefined;
  }
}

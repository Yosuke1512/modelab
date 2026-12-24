// エディタの自動補完。打っている間に、キーワード（for などは end までのひな形）、このファイルの中の名前、
// 関数・変数・スクリプトの名前（コンソールの Tab と同じ候補）を出す。Tab か Enter で入れる。
// ファイル・フォルダの名前（文字列とコマンドの引数）は、文字を打つ邪魔にならないように Ctrl+Space のときだけ出す。

import {
  acceptCompletion,
  autocompletion,
  closeCompletion,
  completeAnyWord,
  selectedCompletion,
  snippetCompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
} from "@codemirror/autocomplete";
import { Prec, type Extension } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { complete, completePath } from "../backend";
import { completionContext, scan, startsString } from "../console/complete";

const keyword = (label: string): Completion => ({ label, type: "keyword" });
const block = (label: string, template: string): Completion => snippetCompletion(template, { label, type: "keyword", detail: "… end", boost: 1 });

const KEYWORDS: Completion[] = [
  block("if", "if ${cond}\n\t${}\nend"),
  block("for", "for ${k} = 1:${n}\n\t${}\nend"),
  block("while", "while ${cond}\n\t${}\nend"),
  block("switch", "switch ${x}\n\tcase ${value}\n\t\t${}\nend"),
  block("try", "try\n\t${}\ncatch ${err}\n\t${}\nend"),
  block("function", "function ${y} = ${name}(${x})\n\t${}\nend"),
  ...["else", "elseif", "case", "otherwise", "catch", "end", "break", "continue", "return"].map(keyword),
];

// 計算の実行中はワークスペースの候補が返らないので、待つのはこの時間まで
const TIMEOUT_MS = 300;
const orEmpty = (names: Promise<string[]>): Promise<string[]> =>
  Promise.race([names.catch(() => []), new Promise<string[]>((resolve) => setTimeout(() => resolve([]), TIMEOUT_MS))]);

async function source(context: CompletionContext): Promise<CompletionResult | null> {
  const line = context.state.doc.lineAt(context.pos);
  const target = completionContext(context.state.sliceDoc(line.from, context.pos));
  if (!target) return null;
  if (target.kind === "path") {
    if (!context.explicit) return null;
    const paths = await orEmpty(completePath(target.token, target.dirsOnly));
    return { from: context.pos - target.token.length, options: paths.map((label) => ({ label, type: "text" })) };
  }
  const from = context.pos - target.prefix.length;
  // S.RiseTime のようなフィールドの名前は候補がない
  if (context.state.sliceDoc(from - 1, from) === ".") return null;
  const words = await completeAnyWord(context);
  const options = [...KEYWORDS];
  const seen = new Set(options.map((o) => o.label));
  const add = (label: string, type: string) => {
    if (seen.has(label) || label === target.prefix) return;
    seen.add(label);
    options.push({ label, type });
  };
  for (const name of await orEmpty(complete(target.prefix))) add(name, "function");
  // 日本語のコメントの語などは除く
  for (const { label } of words?.options ?? []) if (/^[A-Za-z]\w*$/.test(label)) add(label, "variable");
  return { from, options, validFor: /^\w*$/ };
}

// 打った名前がそのまま選ばれているときの Enter は、候補を閉じて改行する（end と打って Enter など）
const enterOnExactMatch = (view: EditorView): boolean => {
  const selected = selectedCompletion(view.state);
  if (!selected || selected.detail) return false;
  const head = view.state.selection.main.head;
  const word = /\w*$/.exec(view.state.sliceDoc(view.state.doc.lineAt(head).from, head))?.[0];
  if (word === selected.label) closeCompletion(view);
  return false;
};

// 値の後ろの「'」は転置なので、自動の組（closeBrackets）にしない（(A + B)'、[1 2]'）
const transpose = EditorView.inputHandler.of((view, from, to, text) => {
  if (text !== "'" || from !== to || view.state.sliceDoc(to, to + 1) === "'") return false;
  const before = scan(view.state.sliceDoc(view.state.doc.lineAt(from).from, from));
  if (before.comment || before.quote || startsString(before.prev)) return false;
  view.dispatch(view.state.replaceSelection("'"), { userEvent: "input.type", scrollIntoView: true });
  return true;
});

/** activateOnTyping が false なら、候補は Ctrl+Space のときだけ */
export const completionExtensions = (activateOnTyping: boolean): Extension => [
  Prec.highest(
    keymap.of([
      { key: "Enter", run: enterOnExactMatch },
      { key: "Tab", run: acceptCompletion },
    ]),
  ),
  Prec.high(transpose),
  autocompletion({ override: [source], activateOnTyping }),
];

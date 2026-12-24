import { ensureSyntaxTree, getIndentation, IndentContext } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import { expect, it } from "vitest";
import { DEFAULTS } from "../settings";
import { editorExtensions, settingsExtension } from "./setup";

// 「|」で Enter を押したときの、次の行の字下げ
function indentAt(text: string, tab_size?: number): number | null {
  const pos = text.indexOf("|");
  const extensions = [settingsExtension({ ...DEFAULTS, editor: { tab_size } }, "matlab"), ...editorExtensions("matlab")];
  const state = EditorState.create({ doc: text.replace("|", ""), extensions });
  return getIndentation(new IndentContext(state, { simulateBreak: pos }), pos);
}

it("Enter を押した行から、次の行の字下げを決める", () => {
  expect(indentAt("x = 1;\nif x|")).toBe(4);
  expect(indentAt("if x\n    y = 1;|\nend")).toBe(4);
  expect(indentAt("if x\n    y = 1;\nend|")).toBe(0);
  expect(indentAt("x = 1;|")).toBe(0);
});

it("字下げの幅は設定に合わせる", () => {
  expect(indentAt("for k = 1:3|", 2)).toBe(2);
  expect(indentAt("for k = 1:3\n  if k|", 2)).toBe(4);
});

// 行ごとの、色分けの種類（文字列・コメント・項目など）と文字
function tokens(language: "matlab" | "toml", doc: string): string[] {
  const state = EditorState.create({ doc, extensions: editorExtensions(language) });
  const out: string[] = [];
  ensureSyntaxTree(state, doc.length, 5000)?.iterate({
    enter: (node) => {
      if (/string|comment|property/i.test(node.name)) out.push(`${node.name}: ${doc.slice(node.from, node.to)}`);
    },
  });
  return out;
}

it("設定ファイルの「'…\\'」の後ろの行を、文字列の色にしない", () => {
  expect(tokens("toml", "folder = 'W:\\home\\yosuke\\'\n## 次")).toEqual(["propertyName: folder", "string: 'W:\\home\\yosuke\\'", "comment: ## 次"]);
  expect(tokens("toml", "commands = [\"a \\\" b\", '']\n# 次")).toEqual(["propertyName: commands", 'string: "a \\" b"', "string: ''", "comment: # 次"]);
  // 書いている途中（閉じていない）
  expect(tokens("toml", 'font = "Casc\n# 次')).toEqual(["propertyName: font", 'string: "Casc', "comment: # 次"]);
  // 複数行の文字列
  expect(tokens("toml", "a = '''x\n# y'''\n# 次").at(-1)).toBe("comment: # 次");
});

it("スクリプトの「'…\\'」の後ろも、文字列の色にしない", () => {
  expect(tokens("matlab", "cd('C:\\work\\')\n% 次")).toEqual(["string: 'C:\\work\\'", "comment: % 次"]);
});

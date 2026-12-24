// CodeMirror の設定。MATLAB 寄りの文法の色分け（Octave の定義を使う）、字下げ、%% のセクションの区切り線、
// 色はデザイントークン（CSS の変数）で決め、ライト・ダークに追従する。

import { HighlightStyle, StreamLanguage, type StreamParser, indentService, indentUnit, syntaxHighlighting } from "@codemirror/language";
import { octave } from "@codemirror/legacy-modes/mode/octave";
import { toml } from "@codemirror/legacy-modes/mode/toml";
import { Compartment, EditorState, Prec, RangeSetBuilder, type Extension } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, type DecorationSet, type ViewUpdate } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import type { Settings } from "../settings";
import { completionExtensions } from "./completion";
import { indentDepth, isSectionHeader } from "./text";

// end・else などを打ち終えたら、その行の字下げを直す（1 段浅くする）
export const matlabLanguage = StreamLanguage.define({
  ...octave,
  languageData: {
    ...octave.languageData,
    indentOnInput: /^\s*(end|else|elseif|case|otherwise|catch)$/,
  },
});

// 1 行の文字列。'…' の中の「\」はただの文字（'C:\work\' はここで終わる）、"…" の中ではエスケープ。
// 閉じていなければ行の終わりまで（次の行には続けない）。3 つ並びの引用符（複数行の文字列）は除く
const TOML_STRING = /^(?:'(?!'')[^']*'?|"(?!"")(?:\\.|[^"\\])*"?)/;

// ライブラリの TOML の色分けは「\'」を '…' の中でもエスケープと読み、後ろの行まで文字列の色にするので、1 行の文字列は先に読む
const tomlLanguage = StreamLanguage.define({
  ...(toml as StreamParser<{ inString: boolean; lhs: boolean; inArray: number }>),
  token(stream, state) {
    if (!state.inString) {
      if (stream.sol() && state.inArray === 0) state.lhs = true;
      if (stream.match(TOML_STRING)) return state.lhs ? "property" : "string";
    }
    return toml.token(stream, state);
  },
});

const highlight = HighlightStyle.define([
  { tag: tags.keyword, color: "var(--ml-syntax-keyword)", fontWeight: "600" },
  { tag: tags.comment, color: "var(--ml-syntax-comment)", fontStyle: "italic" },
  { tag: tags.string, color: "var(--ml-syntax-string)" },
  { tag: tags.number, color: "var(--ml-syntax-number)" },
  { tag: [tags.variableName, tags.standard(tags.variableName)], color: "var(--lc-text)" },
  // 設定ファイル（TOML）の項目と true・false
  { tag: [tags.propertyName, tags.atom], color: "var(--ml-syntax-keyword)" },
  { tag: tags.operator, color: "var(--ml-syntax-operator)" },
]);

const theme = EditorView.theme({
  "&": { height: "100%", fontSize: "var(--ml-code-size)", backgroundColor: "var(--lc-surface)", color: "var(--lc-text)" },
  ".cm-scroller": { fontFamily: "var(--ml-mono)", lineHeight: "1.5" },
  ".cm-gutters": { backgroundColor: "var(--lc-surface-2)", color: "var(--lc-subtle)", borderRight: "1px solid var(--lc-border)" },
  ".cm-activeLine": { backgroundColor: "var(--ml-active-line)" },
  ".cm-activeLineGutter": { backgroundColor: "var(--ml-active-line)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": { backgroundColor: "var(--ml-selection) !important" },
  // 使っているペインはタブの色で分かるので、既定の点線の枠は出さない
  "&.cm-focused": { outline: "none" },
  ".cm-cursor": { borderLeftColor: "var(--lc-text)" },
  // 下のパネル（Vim の : と検索）と補完の候補。CodeMirror の既定の背景は明るい色なので、ダークでは文字が見えなくなる
  ".cm-panels": { backgroundColor: "var(--lc-surface-2)", color: "var(--lc-text)" },
  ".cm-panels.cm-panels-bottom": { borderTop: "1px solid var(--lc-border)" },
  ".cm-vim-panel, .cm-vim-panel input": { color: "var(--lc-text)", fontFamily: "var(--ml-mono)", fontSize: "var(--ml-code-size)" },
  ".cm-textfield, .cm-button": { border: "1px solid var(--lc-border-strong)", background: "var(--lc-surface)", color: "var(--lc-text)" },
  ".cm-tooltip": { border: "1px solid var(--lc-border-strong)", backgroundColor: "var(--lc-surface)", color: "var(--lc-text)" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul": { fontFamily: "var(--ml-mono)" },
  ".cm-tooltip-autocomplete ul li[aria-selected]": { backgroundColor: "var(--lc-accent)", color: "var(--lc-surface)" },
  // %% の行の上に区切り線を引く
  ".cm-section-start": { borderTop: "1px solid var(--lc-accent)", backgroundColor: "var(--ml-section)" },
});

// %% で始まる行に印を付ける
const sectionMark = Decoration.line({ class: "cm-section-start" });

function sectionDecorations(view: EditorView): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  for (const { from, to } of view.visibleRanges) {
    for (let pos = from; pos <= to; ) {
      const line = view.state.doc.lineAt(pos);
      if (line.number > 1 && isSectionHeader(line.text)) builder.add(line.from, line.from, sectionMark);
      pos = line.to + 1;
    }
  }
  return builder.finish();
}

const sections = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;
    constructor(view: EditorView) {
      this.decorations = sectionDecorations(view);
    }
    update(update: ViewUpdate) {
      if (update.docChanged || update.viewportChanged) this.decorations = sectionDecorations(update.view);
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

// 直前の空でない行から字下げを決める（if などの後は 1 段深く、end などは 1 段浅く）
const indentation = indentService.of((context, pos) => {
  const doc = context.state.doc;
  const line = doc.lineAt(pos);
  // Enter を押したときは、行がまだ分かれていないので、カーソルのある行の前半が直前の行になる
  const breaking = context.simulatedBreak === pos;
  for (let n = breaking ? line.number : line.number - 1; n >= 1; n--) {
    const text = n === line.number ? line.text.slice(0, pos - line.from) : doc.line(n).text;
    if (text.trim() === "") continue;
    const prevIndent = /^\s*/.exec(text)?.[0].replace(/\t/g, " ".repeat(context.unit)).length ?? 0;
    const textAfter = context.textAfterPos(pos);
    return indentDepth(text, Math.floor(prevIndent / context.unit), textAfter) * context.unit;
  }
  return 0;
});

/** スクリプト（matlab）か設定ファイル（toml）の、言語と見た目 */
export function editorExtensions(language: "matlab" | "toml"): Extension[] {
  const common = [syntaxHighlighting(highlight), theme];
  return language === "toml" ? [tomlLanguage, ...common] : [matlabLanguage, ...common, sections, indentation];
}

export const settingsCompartment = new Compartment();

/** 設定ファイルの [editor] で変わるところ */
export function settingsExtension({ editor }: Settings, language: "matlab" | "toml"): Extension {
  const unit = editor.tab_size ?? 4;
  return [
    language === "toml" ? [] : completionExtensions(editor.completion !== false),
    indentUnit.of(" ".repeat(unit)),
    EditorState.tabSize.of(unit),
    editor.line_wrap ? EditorView.lineWrapping : [],
    editor.auto_close === false ? Prec.highest(EditorState.languageData.of(() => [{ closeBrackets: { brackets: [] } }])) : [],
  ];
}

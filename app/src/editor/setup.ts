// CodeMirror の設定。MATLAB 寄りの文法の色分け（Octave の定義を使う）、字下げ、%% のセクションの区切り線、
// 色はデザイントークン（CSS の変数）で決め、ライト・ダークに追従する。

import { HighlightStyle, StreamLanguage, indentService, indentUnit, syntaxHighlighting } from "@codemirror/language";
import { octave } from "@codemirror/legacy-modes/mode/octave";
import { RangeSetBuilder, type Extension } from "@codemirror/state";
import { Decoration, EditorView, ViewPlugin, type DecorationSet, type ViewUpdate } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { indentDepth, isSectionHeader } from "./text";

const UNIT = "    ";

// end・else などを打ち終えたら、その行の字下げを直す（1 段浅くする）
export const matlabLanguage = StreamLanguage.define({
  ...octave,
  languageData: {
    ...octave.languageData,
    indentOnInput: /^\s*(end|else|elseif|case|otherwise|catch)$/,
  },
});

const highlight = HighlightStyle.define([
  { tag: tags.keyword, color: "var(--ml-syntax-keyword)", fontWeight: "600" },
  { tag: tags.comment, color: "var(--ml-syntax-comment)", fontStyle: "italic" },
  { tag: tags.string, color: "var(--ml-syntax-string)" },
  { tag: tags.number, color: "var(--ml-syntax-number)" },
  { tag: [tags.variableName, tags.standard(tags.variableName)], color: "var(--lc-text)" },
  { tag: tags.operator, color: "var(--ml-syntax-operator)" },
]);

const theme = EditorView.theme({
  "&": { height: "100%", fontSize: "13px", backgroundColor: "var(--lc-surface)", color: "var(--lc-text)" },
  ".cm-scroller": { fontFamily: "var(--ml-mono)", lineHeight: "1.5" },
  ".cm-gutters": { backgroundColor: "var(--lc-surface-2)", color: "var(--lc-subtle)", borderRight: "1px solid var(--lc-border)" },
  ".cm-activeLine": { backgroundColor: "var(--ml-active-line)" },
  ".cm-activeLineGutter": { backgroundColor: "var(--ml-active-line)" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": { backgroundColor: "var(--ml-selection) !important" },
  ".cm-cursor": { borderLeftColor: "var(--lc-text)" },
  // 下のパネル（Vim の : と検索）と補完の候補。CodeMirror の既定の背景は明るい色なので、ダークでは文字が見えなくなる
  ".cm-panels": { backgroundColor: "var(--lc-surface-2)", color: "var(--lc-text)" },
  ".cm-panels.cm-panels-bottom": { borderTop: "1px solid var(--lc-border)" },
  ".cm-vim-panel, .cm-vim-panel input": { color: "var(--lc-text)", fontFamily: "var(--ml-mono)", fontSize: "13px" },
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
  for (let n = line.number - 1; n >= 1; n--) {
    const prev = doc.line(n);
    if (prev.text.trim() === "") continue;
    const prevIndent = /^\s*/.exec(prev.text)?.[0].replace(/\t/g, UNIT).length ?? 0;
    const textAfter = context.textAfterPos(pos);
    return indentDepth(prev.text, Math.floor(prevIndent / UNIT.length), textAfter) * UNIT.length;
  }
  return 0;
});

export function editorExtensions(): Extension[] {
  return [matlabLanguage, syntaxHighlighting(highlight), theme, sections, indentUnit.of(UNIT), indentation];
}

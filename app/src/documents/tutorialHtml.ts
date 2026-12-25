// チュートリアル（docs/tutorial.md）を HTML にする。中身はアプリに入れた文書だけなので、HTML の無害化はしない。

import { Marked } from "marked";
import { SAMPLES } from "./samples";

export type TutorialHtml = { html: string; chapters: { id: string; title: string }[] };

const escape = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export function tutorialHtml(markdown: string): TutorialHtml {
  const chapters: TutorialHtml["chapters"] = [];
  const marked = new Marked({
    renderer: {
      heading({ tokens, depth, text }) {
        const inner = this.parser.parseInline(tokens);
        if (depth !== 2) return `<h${depth}>${inner}</h${depth}>\n`;
        const id = `tutorial-${chapters.length}`;
        chapters.push({ id, title: text });
        return `<h2 id="${id}">${inner}</h2>\n`;
      },
      // サンプルの名前は、押すとそのファイルを開く
      codespan({ text }) {
        return SAMPLES.includes(text) ? `<button type="button" class="ml-tutorial-sample" data-sample="${text}">${text}</button>` : `<code>${escape(text)}</code>`;
      },
      // リンク先（GitHub のページ）はアプリの中では開けないので、文字だけにする
      link({ tokens }) {
        return this.parser.parseInline(tokens);
      },
    },
  });
  const html = marked.parse(markdown, { async: false });
  return { html, chapters };
}

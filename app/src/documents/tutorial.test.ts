import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";
import { SAMPLES } from "./samples";
import { tutorialHtml } from "./tutorialHtml";

const root = fileURLToPath(new URL("../../..", import.meta.url));
const markdown = readFileSync(`${root}/docs/tutorial.md`, "utf8");
const { html, chapters } = tutorialHtml(markdown);

it("開けるサンプルの一覧は samples/ と同じ", () => {
  expect(SAMPLES).toEqual(readdirSync(`${root}/samples`).filter((name) => /\.(m|mld)$/.test(name)).sort());
});

it("章の目次ができ、レッスンのサンプルはどれも本文から開ける", () => {
  expect(chapters.map((c) => c.title)).toEqual([...markdown.matchAll(/^## (.*)$/gm)].map((m) => m[1]));
  for (const { id } of chapters) expect(html).toContain(`<h2 id="${id}">`);
  for (const name of SAMPLES.filter((n) => n.startsWith("lesson"))) expect(html, name).toContain(`data-sample="${name}"`);
});

it("本文に出てくる .m と .mld は、サンプルにあるか、自分で作る例", () => {
  const names = [...html.matchAll(/<code>([\w]+\.(?:m|mld))<\/code>/g)].map((m) => m[1]);
  expect(names.filter((n) => n !== "myloop.mld")).toEqual([]);
});

it("外のページへのリンクは残さない", () => {
  expect(html).not.toContain("<a ");
});

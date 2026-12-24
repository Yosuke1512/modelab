// TeX → SVG の変換（MathJax）。
// DOM を使わない liteAdaptor で動かし、フォントの字形は SVG のパスとして埋め込む（fontCache: "none"）。
// これにより、画面表示と SVG 書き出しで同じ出力を使える。

import { liteAdaptor } from "@mathjax/src/js/adaptors/liteAdaptor.js";
import { RegisterHTMLHandler } from "@mathjax/src/js/handlers/html.js";
import { TeX } from "@mathjax/src/js/input/tex.js";
import "@mathjax/src/js/input/tex/base/BaseConfiguration.js";
import { mathjax } from "@mathjax/src/js/mathjax.js";
import { SVG } from "@mathjax/src/js/output/svg.js";
import { MathJaxNewcmFont } from "@mathjax/mathjax-newcm-font/js/svg.js";
import { round } from "./svg";

export type MathSvg = { svg: string; width: number; height: number };

const adaptor = liteAdaptor();
RegisterHTMLHandler(adaptor);
const doc = mathjax.document("", {
  InputJax: new TeX({ packages: ["base"] }),
  // MathJax v4 は既定で、インライン数式を「=」などの位置で複数の <svg> に分けて出力する（自動改行のため）。
  // 1 つの <svg> として扱いたいので無効にする
  OutputJax: new SVG({ fontCache: "none", fontData: MathJaxNewcmFont, linebreaks: { inline: false } }),
});

// MathJax の SVG は 1em = 1000 単位で描かれている
const UNITS_PER_EM = 1000;

const cache = new Map<string, MathSvg>();

export function renderTex(tex: string, fontSize: number): MathSvg {
  const key = `${fontSize}\u0000${tex}`;
  let math = cache.get(key);
  if (!math) {
    math = convert(tex, fontSize);
    cache.set(key, math);
  }
  return math;
}

function convert(tex: string, fontSize: number): MathSvg {
  try {
    const svg = adaptor.firstChild(doc.convert(tex, { display: false })) as Parameters<typeof adaptor.outerHTML>[0];
    const [, , w, h] = String(adaptor.getAttribute(svg, "viewBox")).split(/\s+/).map(Number);
    const width = round((w / UNITS_PER_EM) * fontSize);
    const height = round((h / UNITS_PER_EM) * fontSize);
    // ex 単位の大きさと vertical-align を、px の大きさに置き換える
    adaptor.setAttribute(svg, "width", String(width));
    adaptor.setAttribute(svg, "height", String(height));
    adaptor.removeAttribute(svg, "style");
    return { svg: adaptor.outerHTML(svg), width, height };
  } catch {
    return plainText(tex, fontSize);
  }
}

export const escapeXml = (text: string) =>
  text.replace(/[<>&"]/g, (c) => ({ "<": "&lt;", ">": "&gt;", "&": "&amp;", '"': "&quot;" })[c]!);

// MathJax で変換できなかったときは、文字列をそのまま表示する
function plainText(text: string, fontSize: number): MathSvg {
  const width = Math.ceil(text.length * fontSize * 0.6);
  const height = Math.ceil(fontSize * 1.3);
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">` +
    `<text x="0" y="${fontSize}" font-size="${fontSize}" font-family="serif" fill="currentColor">${escapeXml(text)}</text></svg>`;
  return { svg, width, height };
}

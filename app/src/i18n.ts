// 表示の言語（日本語と英語）。画面の文字は tr("日本語", "English") のように 2 つを並べて書き、今の言語の方を使う。
// 文字を出す部品は useLang() を呼んでおくと、言語を切り替えたときに描き直す。
// 言語は画面の右上で選び、localStorage に覚える。Rust の側（エラー・警告・help）にも伝える（App.tsx）。
// 初めて起動したときは、OS の言語が日本語なら日本語、ほかは英語。LANG=C などで OS の言語が分からないときは日本語。

import { useSyncExternalStore } from "react";
import { localeSubstituted } from "./localeGuard";

export type Lang = "ja" | "en";

const STORAGE_KEY = "modelab.language";
const listeners = new Set<() => void>();

export const isLang = (value: unknown): value is Lang => value === "ja" || value === "en";

function stored(): Lang | undefined {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return isLang(value) ? value : undefined;
  } catch {
    return undefined;
  }
}

/** OS の言語（navigator.language）からの既定の言語 */
export function detectLang(language: string | undefined, substituted: boolean): Lang {
  if (substituted || !language) return "ja";
  return language.toLowerCase().startsWith("ja") ? "ja" : "en";
}

let current: Lang = stored() ?? detectLang(typeof navigator === "undefined" ? undefined : navigator.language, localeSubstituted);

export const lang = (): Lang => current;

/** 今の言語の方の文 */
export const tr = (ja: string, en: string): string => (current === "en" ? en : ja);

/** 言語を切り替える（覚えておき、描き直す） */
export function setLang(next: Lang): void {
  if (next === current) return;
  current = next;
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // 覚えられなくても、今の画面は切り替える
  }
  if (typeof document !== "undefined") document.documentElement.lang = next;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** 今の言語。切り替えたときに描き直す */
export const useLang = (): Lang => useSyncExternalStore(subscribe, lang);

if (typeof document !== "undefined") document.documentElement.lang = current;

// 設定ファイル（ホームのフォルダの .modelab）を画面に反映する。読み方と項目は src-tauri/src/settings.rs。
// 読むのは、起動したとき・アプリのエディタで保存したとき・ウィンドウに戻ったとき（ほかのアプリで書き換えたとき）。
// 誤りがあれば、前の設定のまま、ヘッダーで知らせる（App.tsx）。書いていない項目（null）は既定のまま。

import { emit } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useSyncExternalStore } from "react";
import { loadSettings, setLanguage, type EvalError } from "./backend";
import { setVimMode } from "./editor/vimMode";
import { setLang, type Lang } from "./i18n";

const COLOR_KEYS = ["background", "surface", "panel", "border", "text", "muted", "accent", "selection", "error", "warning", "keyword", "comment", "string", "number", "operator"] as const;
export type Palette = Partial<Record<(typeof COLOR_KEYS)[number], string | null>>;

export type Settings = {
  appearance: {
    theme?: "system" | "light" | "dark" | null;
    language?: Lang | null;
    font?: string | null;
    font_size?: number | null;
    ui_font?: string | null;
    zoom?: number | null;
  };
  colors: { light: Palette; dark: Palette };
  editor: { vim?: boolean | null; tab_size?: number | null; line_wrap?: boolean | null; auto_close?: boolean | null; completion?: boolean | null };
  console: { auto_close?: boolean | null };
  startup: { folder?: string | null; path: string[]; commands: string[] };
};

export type SettingsError = { message: string; line: number; column: number };
export type LoadedSettings = { path: string; settings: Settings | null; error: SettingsError | null };

export const DEFAULTS: Settings = { appearance: {}, colors: { light: {}, dark: {} }, editor: {}, console: {}, startup: { path: [], commands: [] } };

type State = {
  settings: Settings;
  // 設定ファイルの場所（読めるまで undefined）
  path?: string;
  error?: SettingsError;
  // ファイルを読めない・作れない
  failure?: string;
};

let state: State = { settings: DEFAULTS };
const listeners = new Set<() => void>();

export const settingsState = (): State => state;
export const settings = (): Settings => state.settings;

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const useSettings = (): State => useSyncExternalStore(subscribe, settingsState);

const COLOR_VARIABLES: Record<(typeof COLOR_KEYS)[number], string[]> = {
  background: ["--lc-bg"],
  surface: ["--lc-surface", "--lc-node-fill"],
  panel: ["--lc-surface-2"],
  border: ["--lc-border"],
  text: ["--lc-text", "--lc-ink"],
  muted: ["--lc-muted"],
  accent: ["--lc-accent"],
  selection: ["--ml-selection"],
  error: ["--lc-danger"],
  warning: ["--ml-warning"],
  keyword: ["--ml-syntax-keyword"],
  comment: ["--ml-syntax-comment"],
  string: ["--ml-syntax-string"],
  number: ["--ml-syntax-number"],
  operator: ["--ml-syntax-operator"],
};

const family = (name: string) => `"${name.replace(/["\\]/g, "\\$&")}"`;

/** 設定で変える CSS の変数。設定していないものは入れない */
export function cssVariables({ appearance, colors }: Settings, dark: boolean): Record<string, string> {
  const out: Record<string, string> = {};
  const palette = dark ? colors.dark : colors.light;
  for (const key of COLOR_KEYS) {
    const color = palette[key];
    if (color) for (const name of COLOR_VARIABLES[key]) out[name] = color;
  }
  if (palette.accent) {
    // 強調の色から作る色（ボタンに乗せたとき、薄い背景）
    out["--lc-accent-hover"] = `color-mix(in srgb, ${palette.accent} 85%, var(--lc-text))`;
    out["--lc-accent-soft"] = `color-mix(in srgb, ${palette.accent} 15%, var(--lc-surface))`;
  }
  // 指定したフォントにない文字（日本語など）は、既定のフォントで出す
  if (appearance.font) out["--ml-mono"] = `${family(appearance.font)}, var(--ml-mono-default)`;
  if (appearance.ui_font) out["--lc-font"] = `${family(appearance.ui_font)}, system-ui, sans-serif`;
  if (appearance.font_size) out["--ml-code-size"] = `${appearance.font_size}px`;
  return out;
}

const darkQuery = () => window.matchMedia("(prefers-color-scheme: dark)");
let applied: string[] = [];

function applyStyle(): void {
  const root = document.documentElement;
  const theme = state.settings.appearance.theme ?? "system";
  if (theme === "system") delete root.dataset.theme;
  else root.dataset.theme = theme;
  const dark = theme === "system" ? darkQuery().matches : theme === "dark";
  for (const name of applied) root.style.removeProperty(name);
  const variables = cssVariables(state.settings, dark);
  applied = Object.keys(variables);
  for (const name of applied) root.style.setProperty(name, variables[name]);
}

/** 表示の言語を切り替える。Rust の側（エラー・警告・help）に伝えてから画面を描き直し、図のウィンドウにも伝える */
export async function changeLanguage(next: Lang): Promise<void> {
  await setLanguage(next).catch(() => {});
  setLang(next);
  void emit("language-changed", next);
}

/** next を反映する。言語・Vim・拡大率は、設定ファイルで変わったときだけ（画面で切り替えたものを、読み直すたびに戻さない） */
async function apply(next: Settings): Promise<void> {
  const previous = state.settings;
  state = { ...state, settings: next, error: undefined, failure: undefined };
  applyStyle();
  const { theme, language, zoom } = next.appearance;
  if ((theme ?? "system") !== (previous.appearance.theme ?? "system")) {
    // ウィンドウの枠の明暗
    void getCurrentWindow().setTheme(theme === "light" || theme === "dark" ? theme : null).catch(() => {});
  }
  if ((zoom ?? 1) !== (previous.appearance.zoom ?? 1)) void getCurrentWebview().setZoom(zoom ?? 1).catch(() => {});
  if (typeof next.editor.vim === "boolean" && next.editor.vim !== previous.editor.vim) setVimMode(next.editor.vim);
  if (language && language !== previous.appearance.language) await changeLanguage(language);
}

/** 設定ファイルを読んで反映する（なければ、ひな形ができる） */
export async function reloadSettings(): Promise<void> {
  try {
    const loaded = await loadSettings();
    state = { ...state, path: loaded.path };
    if (loaded.settings) await apply(loaded.settings);
    else state = { ...state, error: loaded.error ?? undefined, failure: undefined };
  } catch (error) {
    state = { ...state, failure: String(error) };
  }
  for (const listener of listeners) listener();
}

/** 起動したときに読み、OS の明暗と、ほかのアプリでの書き換えに合わせる */
export async function startSettings(): Promise<void> {
  darkQuery().addEventListener("change", applyStyle);
  window.addEventListener("focus", () => void reloadSettings());
  await reloadSettings();
}

/** エディタで行に印を付ける形にした、設定ファイルの誤り */
export const asEvalError = (error: SettingsError): EvalError => ({
  message: error.message,
  identifier: "",
  location: { file: null, function: null, line: error.line, column: error.column },
  stack: [],
});

const quoted = (text: string) => `'${text.replace(/'/g, "''")}'`;

/** 起動したときに、コンソールで順に実行する命令（フォルダの設定と、そのほかの命令） */
export function startupCommands({ startup }: Settings, skipFolder: boolean): { setup: string[]; commands: string[] } {
  const setup: string[] = [];
  if (startup.folder && !skipFolder) setup.push(`cd(${quoted(startup.folder)});`);
  // addpath は先頭に足すので、書いた順に探すように後ろから足す
  setup.push(...[...startup.path].reverse().map((dir) => `addpath(${quoted(dir)});`));
  return { setup, commands: startup.commands.filter((command) => command.trim() !== "") };
}

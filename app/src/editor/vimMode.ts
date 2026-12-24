// エディタの Vim のキー操作（@replit/codemirror-vim）。ツールバーの「Vim」で切り替え、localStorage に覚える。
// 開いているすべてのエディタで共通。:w で保存、:q でタブを閉じる、:wq・:x で保存して閉じる。

import { Compartment, type Extension } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { Vim, getCM, vim } from "@replit/codemirror-vim";
import { useSyncExternalStore } from "react";

const STORAGE_KEY = "modelab.editor.vim";
const listeners = new Set<() => void>();

function stored(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === "on";
  } catch {
    return false;
  }
}

let current = stored();

export const vimMode = (): boolean => current;

export function setVimMode(on: boolean): void {
  if (on === current) return;
  current = on;
  try {
    localStorage.setItem(STORAGE_KEY, on ? "on" : "off");
  } catch {
    // 覚えられなくても、今の画面は切り替える
  }
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const useVimMode = (): boolean => useSyncExternalStore(subscribe, vimMode);

export const vimCompartment = new Compartment();
// status: 下の行に今のモード（NORMAL・INSERT など）を出す
export const vimExtension = (on: boolean): Extension => (on ? vim({ status: true }) : []);

/** Vim の挿入モード以外か（Tab で字下げしないように） */
export const vimNormalMode = (view: EditorView): boolean => {
  const state = getCM(view)?.state.vim;
  return !!state && !state.insertMode;
};

type Actions = { save: () => Promise<boolean>; close: () => void };
const actions = new WeakMap<EditorView, Actions>();

/** : のコマンドで呼ぶ、エディタごとの処理を登録する */
export const registerVimActions = (view: EditorView, value: Actions): void => void actions.set(view, value);

const saveAndClose = async (target: Actions | undefined) => {
  if (target && (await target.save())) target.close();
};
Vim.defineEx("write", "w", (cm) => void actions.get(cm.cm6)?.save());
Vim.defineEx("quit", "q", (cm) => actions.get(cm.cm6)?.close());
Vim.defineEx("wq", "wq", (cm) => void saveAndClose(actions.get(cm.cm6)));
Vim.defineEx("xit", "x", (cm) => void saveAndClose(actions.get(cm.cm6)));

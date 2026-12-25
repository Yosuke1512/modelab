// ペインの間を Ctrl+H・J・K・L か Ctrl+矢印キーで移り、Shift も押すとその向きに分ける。ペインの中のタブは Ctrl+Tab と Ctrl+Shift+Tab で移る。

import type { Side } from "./panes";

const KEYS: Record<string, Side> = { h: "left", j: "down", k: "up", l: "right", arrowleft: "left", arrowdown: "down", arrowup: "up", arrowright: "right" };

type Key = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey" | "isComposing">;

const sideOf = (event: Key): Side | undefined => {
  if (!event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return undefined;
  const key = event.key.toLowerCase();
  return Object.hasOwn(KEYS, key) ? KEYS[key] : undefined;
};

/** ペインを分けるキー（Ctrl+Shift+H・J・K・L か Ctrl+Shift+矢印キー）なら、新しいペインを作る向き */
export const splitKey = (event: Key): Side | undefined => (event.shiftKey ? sideOf(event) : undefined);

/** ペインを移るキーなら、その向き。arrow は矢印キーか（移る先がなければ、単語ごとの移動などのふつうの働きに任せる） */
export function paneKey(event: Key): { side: Side; arrow: boolean } | undefined {
  const side = event.shiftKey ? undefined : sideOf(event);
  return side && { side, arrow: event.key.startsWith("Arrow") };
}

/** タブを移るキー（Ctrl+Tab で次、Ctrl+Shift+Tab で前）なら、その向き */
export function tabKey(event: Key): 1 | -1 | undefined {
  if (event.key !== "Tab" || !event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return undefined;
  return event.shiftKey ? -1 : 1;
}

/** ペインで前に出ている文書の、キー入力を受けるところ（エディタの本文、行列の表、チュートリアルの本文。ほかは文書の枠）に移る */
export function focusDocument(pane: Element | null | undefined): void {
  const target = pane?.querySelector<HTMLElement>(".ml-editor-host .cm-content, .ml-matrix-scroll, .ml-tutorial-body") ?? (pane as HTMLElement | null | undefined);
  target?.focus({ preventScroll: true });
}

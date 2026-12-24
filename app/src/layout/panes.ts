// 文書の領域の分割。左右・上下に 2 つに分ける木で持ち、葉（ペイン）がタブの並びを持つ。
// 位置と大きさは、領域全体を 1 とした割合で表す。

export type Pane = { type: "pane"; id: number; tabs: string[]; active: string };
// x は左右、y は上下に並べる。ratio は first の割合
export type Split = { type: "split"; id: number; axis: "x" | "y"; ratio: number; first: Node; second: Node };
export type Node = Pane | Split;
// focus は、ファイルを開く先で、ショートカットを受けるペイン
export type Layout = { root: Node; focus: number; nextId: number };

export type Side = "left" | "right" | "up" | "down";
export type Rect = { x: number; y: number; w: number; h: number };

// コンソールの番号（文書の領域のすぐ下にあるペインとして、移る先を決める）
export const CONSOLE = 0;
const RATIO_LIMIT = 0.1;

export const emptyLayout = (): Layout => ({ root: { type: "pane", id: 1, tabs: [], active: "" }, focus: 1, nextId: 2 });

export const panesOf = (node: Node): Pane[] => (node.type === "pane" ? [node] : [...panesOf(node.first), ...panesOf(node.second)]);
export const paneOf = (layout: Layout, tab: string): Pane | undefined => panesOf(layout.root).find((p) => p.tabs.includes(tab));

function mapNode(node: Node, id: number, change: (node: Node) => Node): Node {
  if (node.id === id) return change(node);
  if (node.type === "pane") return node;
  const first = mapNode(node.first, id, change);
  const second = mapNode(node.second, id, change);
  return first === node.first && second === node.second ? node : { ...node, first, second };
}

const changePane = (layout: Layout, id: number, change: (pane: Pane) => Pane): Layout => ({
  ...layout,
  root: mapNode(layout.root, id, (node) => (node.type === "pane" ? change(node) : node)),
});

export const focusPane = (layout: Layout, id: number): Layout =>
  layout.focus === id || !panesOf(layout.root).some((p) => p.id === id) ? layout : { ...layout, focus: id };

/** タブを開く。もう開いていれば、そのペインで前に出す。pane がなければ、使っているペインに足す */
export function openTab(layout: Layout, tab: string, pane = layout.focus): Layout {
  const target = paneOf(layout, tab)?.id ?? pane;
  return focusPane(showTab(layout, tab, target), target);
}

/** 使っているペインを変えずに、タブを前に出す（なければ pane に足す） */
export const showTab = (layout: Layout, tab: string, pane: number): Layout =>
  changePane(layout, paneOf(layout, tab)?.id ?? pane, (p) => ({ ...p, tabs: p.tabs.includes(tab) ? p.tabs : [...p.tabs, tab], active: tab }));

/** 使っているペインの中で、step だけ隣のタブ（端の次は反対の端）。ほかにタブがなければ undefined */
export function nextTab(layout: Layout, step: 1 | -1): string | undefined {
  const pane = panesOf(layout.root).find((p) => p.id === layout.focus);
  if (!pane || pane.tabs.length < 2) return undefined;
  return pane.tabs[(pane.tabs.indexOf(pane.active) + step + pane.tabs.length) % pane.tabs.length];
}

/** 新しい図を出すペイン。ほかの図があるペイン、空のペイン、使っているペインの順 */
export function paneForFigure(layout: Layout, isFigure: (tab: string) => boolean): number {
  const panes = panesOf(layout.root);
  return (panes.find((p) => p.tabs.some(isFigure)) ?? panes.find((p) => p.tabs.length === 0))?.id ?? layout.focus;
}

/** ペインをなくし、隣を広げる（最後の 1 つは残す） */
export function removePane(layout: Layout, id: number): Layout {
  let heir: number | undefined;
  const remove = (node: Node): Node => {
    if (node.type === "pane") return node;
    for (const [child, other] of [
      [node.first, node.second],
      [node.second, node.first],
    ]) {
      if (child.type === "pane" && child.id === id) {
        heir = panesOf(other)[0].id;
        return other;
      }
    }
    return { ...node, first: remove(node.first), second: remove(node.second) };
  };
  const root = remove(layout.root);
  return heir === undefined ? layout : { ...layout, root, focus: layout.focus === id ? heir : layout.focus };
}

/** タブを消す。前に出していたら左の隣を出し、ペインが空になったらなくす */
export function closeTab(layout: Layout, tab: string): Layout {
  const pane = paneOf(layout, tab);
  if (!pane) return layout;
  const index = pane.tabs.indexOf(tab);
  const tabs = pane.tabs.filter((t) => t !== tab);
  const active = pane.active === tab ? (tabs[Math.max(0, index - 1)] ?? "") : pane.active;
  const next = changePane(layout, pane.id, (p) => ({ ...p, tabs, active }));
  return tabs.length === 0 ? removePane(next, pane.id) : next;
}

/** タブを、pane の index 番目へ移す */
export function moveTab(layout: Layout, tab: string, pane: number, index: number): Layout {
  const source = paneOf(layout, tab);
  if (!source || !panesOf(layout.root).some((p) => p.id === pane)) return layout;
  const insert = (p: Pane): Pane => {
    const tabs = p.tabs.filter((t) => t !== tab);
    tabs.splice(index, 0, tab);
    return { ...p, tabs, active: tab };
  };
  if (source.id === pane) return focusPane(changePane(layout, pane, insert), pane);
  return focusPane(changePane(closeTab(layout, tab), pane, insert), pane);
}

/** 使っているペインを side の側に分ける。タブが 2 つ以上あれば、今のタブを新しいペインに移し、1 つなら空のペインを作る */
export function splitFocused(layout: Layout, side: Side): Layout {
  const pane = panesOf(layout.root).find((p) => p.id === layout.focus);
  return pane ? splitPane(layout, pane.id, side, pane.tabs.length > 1 ? pane.active : undefined) : layout;
}

/** ペインを分け、side の側に新しいペインを作る。tab があれば、そこへ移す */
export function splitPane(layout: Layout, pane: number, side: Side, tab?: string): Layout {
  const source = tab === undefined ? undefined : paneOf(layout, tab);
  // 1 つしかないタブで自分のペインを分けても、元のペインが空になって消えるだけ
  if (source?.id === pane && source.tabs.length === 1) return layout;
  const base = tab === undefined ? layout : closeTab(layout, tab);
  if (!panesOf(base.root).some((p) => p.id === pane)) return layout;
  const created: Pane = { type: "pane", id: layout.nextId, tabs: tab === undefined ? [] : [tab], active: tab ?? "" };
  const before = side === "left" || side === "up";
  const root = mapNode(base.root, pane, (node) => ({
    type: "split",
    id: layout.nextId + 1,
    axis: side === "left" || side === "right" ? "x" : "y",
    ratio: 0.5,
    first: before ? created : node,
    second: before ? node : created,
  }));
  return { root, focus: created.id, nextId: layout.nextId + 2 };
}

export const setRatio = (layout: Layout, split: number, ratio: number): Layout => ({
  ...layout,
  root: mapNode(layout.root, split, (node) => (node.type === "split" ? { ...node, ratio: Math.min(1 - RATIO_LIMIT, Math.max(RATIO_LIMIT, ratio)) } : node)),
});

export type Placed = { panes: { pane: Pane; rect: Rect }[]; splits: { split: Split; rect: Rect }[] };

/** それぞれのペインと仕切り（分ける前の範囲）の位置 */
export function place(node: Node, rect: Rect = { x: 0, y: 0, w: 1, h: 1 }): Placed {
  if (node.type === "pane") return { panes: [{ pane: node, rect }], splits: [] };
  const { x, y, w, h } = rect;
  const r = node.ratio;
  const [a, b]: Rect[] =
    node.axis === "x"
      ? [
          { x, y, w: w * r, h },
          { x: x + w * r, y, w: w * (1 - r), h },
        ]
      : [
          { x, y, w, h: h * r },
          { x, y: y + h * r, w, h: h * (1 - r) },
        ];
  const first = place(node.first, a);
  const second = place(node.second, b);
  return { panes: [...first.panes, ...second.panes], splits: [{ split: node, rect }, ...first.splits, ...second.splits] };
}

/** from（ペインの番号か CONSOLE）から side の向きに隣り合うペイン。いくつもあれば、recent で先に出てくる（最近使った）もの */
export function neighbor(layout: Layout, from: number, side: Side, recent: readonly number[]): number | undefined {
  const all = [...place(layout.root).panes.map(({ pane, rect }) => ({ id: pane.id, ...rect })), { id: CONSOLE, x: 0, y: 1, w: 1, h: 1 }];
  const here = all.find((r) => r.id === from);
  if (!here) return undefined;
  const EPS = 1e-6;
  const overlap = (a: number, aSize: number, b: number, bSize: number) => Math.min(a + aSize, b + bSize) - Math.max(a, b) > EPS;
  const touches = (r: Rect) => {
    if (side === "left" || side === "right") {
      const gap = side === "left" ? here.x - (r.x + r.w) : r.x - (here.x + here.w);
      return Math.abs(gap) < EPS && overlap(here.y, here.h, r.y, r.h);
    }
    const gap = side === "up" ? here.y - (r.y + r.h) : r.y - (here.y + here.h);
    return Math.abs(gap) < EPS && overlap(here.x, here.w, r.x, r.w);
  };
  const rank = (id: number) => (recent.includes(id) ? recent.indexOf(id) : recent.length);
  return all.filter((r) => r.id !== from && touches(r)).sort((a, b) => rank(a.id) - rank(b.id))[0]?.id;
}

/** タブを落とす場所。x・y はペインの中身の中の割合。端の 1/4 ならその側に分け、真ん中ならそのペインに入れる */
export function dropSide(x: number, y: number): Side | "center" {
  const edges: [number, Side][] = [
    [x, "left"],
    [1 - x, "right"],
    [y, "up"],
    [1 - y, "down"],
  ];
  const [distance, side] = edges.reduce((a, b) => (b[0] < a[0] ? b : a));
  return distance < 0.25 ? side : "center";
}

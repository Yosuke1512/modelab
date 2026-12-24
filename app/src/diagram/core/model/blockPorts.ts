// 中身の図（サブシステム）の端子と、親の図のブロックのポートを合わせる。
// 端子が 1 入力 1 出力なら、ブロックは ports を持たず、ポートは in と out（前の形の図と同じ）。

import type { BlockNode, BlockPorts, Diagram, PortRef, Terminal, Wire } from "./types";

export const inPort = (id: string): string => `in_${id}`;
export const outPort = (id: string): string => `out_${id}`;

// 中身の図の端子。inputs・outputs は上から下の順。first は、いちばん先に置いた入力と出力の ID
// （1 入力 1 出力から端子を増やしたときに、in と out につながっていた線の移り先にする）
export type Terminals = BlockPorts & { first: { input?: string; output?: string } };

export function terminalsOf(child: Diagram): Terminals {
  const pick = (kind: "input" | "output") => child.nodes.flatMap((n) => (n.kind === kind ? [n] : []));
  const sorted = (kind: "input" | "output"): Terminal[] =>
    pick(kind)
      .sort((a, b) => a.position.y - b.position.y || a.position.x - b.position.x)
      .map(({ id, label }) => ({ id, label }));
  return { inputs: sorted("input"), outputs: sorted("output"), first: { input: pick("input")[0]?.id, output: pick("output")[0]?.id } };
}

const samePorts = (a?: BlockPorts, b?: BlockPorts) => {
  const key = (p?: BlockPorts) => JSON.stringify(p && [p.inputs, p.outputs].map((list) => list.map((t) => [t.id, t.label])));
  return key(a) === key(b);
};

/** ブロックのポートを端子に合わせる。なくなった端子につながる線は消す。terminals がなければ（中身の図を外したとき）、1 入力 1 出力に戻す */
export function syncBlockPorts(diagram: Diagram, blockId: string, terminals?: Terminals): Diagram {
  const block = diagram.nodes.find((n): n is BlockNode => n.id === blockId && n.kind === "block");
  if (!block) return diagram;
  const single = !terminals || (terminals.inputs.length === 1 && terminals.outputs.length === 1);
  const ports: BlockPorts | undefined = single ? undefined : { inputs: terminals.inputs, outputs: terminals.outputs };
  if (samePorts(block.ports, ports)) return diagram;

  // 今のポートの名前を、新しい名前にする（なくなったら undefined）
  const rename = (port: string, input: boolean): string | undefined => {
    const [plain, named] = input ? (["in", inPort] as const) : (["out", outPort] as const);
    const old = block.ports && (input ? block.ports.inputs : block.ports.outputs);
    const first = input ? terminals?.first.input : terminals?.first.output;
    const id = old ? old.find((t) => named(t.id) === port)?.id : first;
    if (!terminals) return old && old[0]?.id === id ? plain : undefined;
    const list = input ? terminals.inputs : terminals.outputs;
    if (id === undefined || !list.some((t) => t.id === id)) return undefined;
    return single ? plain : named(id);
  };
  const move = (ref: PortRef, input: boolean): PortRef | undefined => {
    if (ref.nodeId !== blockId) return ref;
    const port = rename(ref.port, input);
    return port === undefined ? undefined : { ...ref, port };
  };
  const { ports: _, ...rest } = block;
  const next: BlockNode = ports ? { ...rest, ports } : rest;
  return {
    ...diagram,
    nodes: diagram.nodes.map((n) => (n === block ? next : n)),
    wires: diagram.wires.flatMap((wire): Wire[] => {
      const from = move(wire.from, false);
      const to = move(wire.to, true);
      if (!from || !to) return [];
      return from === wire.from && to === wire.to ? [wire] : [{ ...wire, from, to }];
    }),
  };
}

/** 中身の図を持つすべてのブロックのポートを合わせる。children は、中身の図のファイル名と端子（読めなかった図はそのままにする） */
export const syncAllPorts = (diagram: Diagram, children: ReadonlyMap<string, Terminals>): Diagram =>
  diagram.nodes.reduce((d, node) => {
    const terminals = node.kind === "block" && node.ref ? children.get(node.ref) : undefined;
    return terminals ? syncBlockPorts(d, node.id, terminals) : d;
  }, diagram);

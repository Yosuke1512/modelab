// 実行中に届く出力のかたまりと、実行の結果を、正しい順に並べる。
// かたまり（seq は 0 から順）は届いた順に出す。結果は、送ったかたまりをすべて受け取ってから、
// 残りの出力を足す（結果がかたまりより先に届くことがあるため）。

import type { EvalReply, OutputItem } from "../backend";

export type StreamEvent = { type: "items"; items: OutputItem[] } | { type: "done"; reply: EvalReply };

export class StreamAssembler {
  private received = 0;
  private pending = new Map<number, OutputItem[]>();
  private reply: EvalReply | undefined;
  private finished = false;

  constructor(private readonly emit: (event: StreamEvent) => void) {}

  chunk(seq: number, items: OutputItem[]): void {
    if (this.finished) return;
    this.pending.set(seq, items);
    // 順番の来たかたまりから出す
    while (this.pending.has(this.received)) {
      const next = this.pending.get(this.received)!;
      this.pending.delete(this.received);
      this.received++;
      this.emit({ type: "items", items: next });
    }
    this.tryFinish();
  }

  done(reply: EvalReply): void {
    this.reply = reply;
    this.tryFinish();
  }

  private tryFinish(): void {
    if (this.finished || !this.reply || this.received < this.reply.streamed) return;
    this.finished = true;
    this.emit({ type: "done", reply: this.reply });
  }
}

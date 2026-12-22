// 依頼が変わるたびに（少し待ってから）SymPy で整理し直す。古い依頼の結果は捨てる。

import { useEffect, useState } from "react";
import { isCasLoaded, simplifyTransferFunction } from "../../cas/client";
import type { CasRequest, CasResult } from "../../cas/request";

export type SimplifyState =
  | { status: "idle" }
  | { status: "loading"; firstLoad: boolean }
  | { status: "done"; result: CasResult }
  | { status: "error"; message: string };

// 図の編集中に何度も計算しないよう、変更が落ち着いてから依頼する
const DEBOUNCE_MS = 250;

export function useSimplify(request: CasRequest | undefined, enabled: boolean): SimplifyState {
  const key = enabled && request ? JSON.stringify(request) : undefined;
  const [settled, setSettled] = useState<{ key: string; state: SimplifyState }>();

  useEffect(() => {
    if (!key || !request) return;
    let cancelled = false;
    const timer = setTimeout(() => {
      simplifyTransferFunction(request).then(
        (result) => !cancelled && setSettled({ key, state: { status: "done", result } }),
        (error: Error) => !cancelled && setSettled({ key, state: { status: "error", message: error.message } }),
      );
    }, DEBOUNCE_MS);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
    // request は key（その JSON）から決まるので、key だけを見る
  }, [key]);

  if (!key) return { status: "idle" };
  if (settled?.key !== key) return { status: "loading", firstLoad: !isCasLoaded() };
  return settled.state;
}

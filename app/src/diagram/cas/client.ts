// SymPy の Web Worker への依頼。Worker は最初の依頼のときに作る。

import type { CasRequest, CasResult } from "./request";

type Pending = { resolve: (result: CasResult) => void; reject: (error: Error) => void };
type Reply = { id: number; result?: CasResult; error?: string };

let worker: Worker | undefined;
let loaded = false;
let nextId = 0;
const pending = new Map<number, Pending>();

// Python の例外はトレースバック全体が届くので、最後の行（例外の種類とメッセージ）だけを使う
const lastLine = (message: string) => message.trim().split("\n").at(-1) ?? message;

function getWorker(): Worker {
  if (worker) return worker;
  worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  worker.onmessage = (event: MessageEvent<Reply>) => {
    const { id, result, error } = event.data;
    const request = pending.get(id);
    pending.delete(id);
    if (result) {
      loaded = true;
      request?.resolve(result);
    } else {
      request?.reject(new Error(lastLine(error ?? "SymPy での計算に失敗しました")));
    }
  };
  // Worker のスクリプト自体を読めなかったとき（ページを開いた後にサーバーが止まった、アプリが更新されてファイル名が変わったなど）は、
  // message が空で届く。次の依頼では Worker を作り直す
  worker.onerror = (event) => {
    const message =
      event.message ||
      "計算用のスクリプトを読み込めませんでした。ページを開いた後にサーバーが止まったか、アプリが更新された可能性があります。ページを再読み込みしてください";
    for (const request of pending.values()) request.reject(new Error(message));
    pending.clear();
    worker?.terminate();
    worker = undefined;
  };
  return worker;
}

// SymPy をすでに読み込んだか（初回の読み込みには時間がかかるので、表示を変えるのに使う）
export const isCasLoaded = () => loaded;

export function simplifyTransferFunction(request: CasRequest): Promise<CasResult> {
  return new Promise((resolve, reject) => {
    const id = nextId++;
    pending.set(id, { resolve, reject });
    getWorker().postMessage({ id, request });
  });
}

// SymPy（Pyodide）を動かす Web Worker。最初の依頼を受けたときに Pyodide と SymPy を CDN から読み込む。

import type { CasRequest, CasResult } from "./request";
import SIMPLIFY_PY from "./simplify.py?raw";

const PYODIDE_URL = "https://cdn.jsdelivr.net/pyodide/v314.0.8/full/";

type PyFunction = ((arg: string) => string) & { destroy(): void };
type Pyodide = {
  loadPackage(names: string[]): Promise<void>;
  runPython(code: string): unknown;
  globals: { get(name: string): PyFunction };
};

let simplifyTf: Promise<PyFunction> | undefined;

async function load(): Promise<PyFunction> {
  const { loadPyodide } = (await import(/* @vite-ignore */ `${PYODIDE_URL}pyodide.mjs`)) as {
    loadPyodide(options: { indexURL: string }): Promise<Pyodide>;
  };
  const pyodide = await loadPyodide({ indexURL: PYODIDE_URL });
  await pyodide.loadPackage(["sympy"]);
  pyodide.runPython(SIMPLIFY_PY);
  return pyodide.globals.get("simplify_tf");
}

self.onmessage = async (event: MessageEvent<{ id: number; request: CasRequest }>) => {
  const { id, request } = event.data;
  try {
    // 読み込みに失敗したら、次の依頼でやり直す
    simplifyTf ??= load().catch((error: unknown) => {
      simplifyTf = undefined;
      throw error;
    });
    const simplify = await simplifyTf;
    const result = JSON.parse(simplify(JSON.stringify(request))) as CasResult;
    self.postMessage({ id, result });
  } catch (error) {
    self.postMessage({ id, error: error instanceof Error ? error.message : String(error) });
  }
};

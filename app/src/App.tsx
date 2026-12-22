// メインウィンドウ。上端のヘッダ、中央の上にブロック線図、下にコンソール、右に変数ブラウザを並べる。
// ブロック線図のエディタは loop-canvas から写したもの（diagram/）で、操作ボタンはヘッダに置く。

import { ReactFlowProvider } from "@xyflow/react";
import { useState } from "react";
import type { VarInfo } from "./backend";
import { Console } from "./console/Console";
import { sampleDiagram } from "./diagram/core/model/sample";
import { DEFAULT_FILE_NAME } from "./diagram/io/file";
import { ARROW_MARKERS } from "./diagram/render/svg";
import { Editor } from "./diagram/ui/Editor";
import { VariableBrowser } from "./workspace/VariableBrowser";

export function App() {
  const [toolbarSlot, setToolbarSlot] = useState<HTMLElement | null>(null);
  const [variables, setVariables] = useState<VarInfo[]>([]);

  return (
    <div className="lc-app">
      <header className="lc-header">
        <span className="ml-brand">modelab</span>
        <div className="lc-header-slot" ref={setToolbarSlot} />
      </header>
      {/* 信号線の矢印の定義だけを置く、見えない SVG */}
      <svg className="lc-defs" aria-hidden="true" dangerouslySetInnerHTML={{ __html: `<defs>${ARROW_MARKERS}</defs>` }} />
      <div className="ml-body">
        <main className="ml-center">
          <section className="ml-documents" aria-label="ブロック線図">
            <div className="lc-panes">
              <ReactFlowProvider>
                <Editor
                  initialDiagram={sampleDiagram}
                  initialFile={{ name: DEFAULT_FILE_NAME }}
                  active
                  toolbarSlot={toolbarSlot}
                  variablesSlot={null}
                />
              </ReactFlowProvider>
            </div>
          </section>
          <section className="ml-console-area" aria-label="コンソール">
            <Console onVariables={setVariables} />
          </section>
        </main>
        <aside className="ml-side" aria-label="ワークスペース">
          <VariableBrowser variables={variables} />
        </aside>
      </div>
    </div>
  );
}

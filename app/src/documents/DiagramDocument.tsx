// ブロック線図の文書。ファイルを読み終えてから、loop-canvas のエディタを出す。source がなければ新しい図（空の図）。
// loop-canvas の図（.json）に文字パラメータの値があれば、ワークスペースの変数にするかを聞く（仕様書 12 章）。

import { ReactFlowProvider } from "@xyflow/react";
import { useEffect, useState } from "react";
import { parseDiagram } from "../diagram/core/model/serialize";
import type { Diagram } from "../diagram/core/model/types";
import { DEFAULT_FILE_NAME, readFile, type DiagramFile } from "../diagram/io/file";
import { Editor } from "../diagram/ui/Editor";

export const EMPTY_DIAGRAM: Diagram = { version: 2, nodes: [], wires: [] };

type Loaded = { diagram: Diagram; file: DiagramFile } | { error: string };

type Props = {
  // 開いたファイル（なければ新しい図）
  source?: string;
  // 現在のフォルダ（まだ保存先のない図の、保存のダイアログを開く場所）
  cwd: string;
  active: boolean;
  toolbarSlot: HTMLElement | null;
  onDirtyChange: (dirty: boolean) => void;
  onFileChange: (file: DiagramFile) => void;
  // loop-canvas の図の文字パラメータの値（ワークスペースに入れるか聞く）
  onParameters: (values: Record<string, number>) => void;
  // ワークスペースが変わるたびに増える数と、黙って実行する文（伝達関数のパネルで使う）
  workspaceVersion: number;
  onEval: (code: string) => Promise<string | undefined>;
};

export function DiagramDocument({ source, cwd, active, toolbarSlot, onDirtyChange, onFileChange, onParameters, workspaceVersion, onEval }: Props) {
  const [loaded, setLoaded] = useState<Loaded | undefined>(() =>
    source ? undefined : { diagram: EMPTY_DIAGRAM, file: { name: DEFAULT_FILE_NAME, dir: cwd } },
  );

  useEffect(() => {
    if (!source) return;
    let cancelled = false;
    readFile(source)
      .then(({ text, file }) => {
        if (cancelled) return;
        const diagram = parseDiagram(text);
        setLoaded({ diagram, file });
        if (/\.json$/i.test(source) && diagram.parameters && Object.keys(diagram.parameters).length > 0) onParameters(diagram.parameters);
      })
      .catch((error: unknown) => !cancelled && setLoaded({ error: error instanceof Error ? error.message : String(error) }));
    return () => {
      cancelled = true;
    };
    // 開いたファイルは変わらない（別のファイルは別の文書として開く）
  }, [source]);

  if (!loaded) return <div className="ml-doc-message">読み込んでいます…</div>;
  if ("error" in loaded) return <div className="ml-doc-message ml-doc-error">{loaded.error}</div>;
  return (
    <div className="lc-panes">
      <ReactFlowProvider>
        <Editor
          initialDiagram={loaded.diagram}
          initialFile={loaded.file}
          folder={cwd}
          active={active}
          toolbarSlot={toolbarSlot}
          variablesSlot={null}
          onDirtyChange={onDirtyChange}
          onFileChange={onFileChange}
          workspaceVersion={workspaceVersion}
          onEval={onEval}
        />
      </ReactFlowProvider>
    </div>
  );
}

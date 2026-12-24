// ブロック線図の文書。ファイルを読み終えてから、loop-canvas のエディタを出す。source がなければ新しい図（空の図）。
// loop-canvas の図（.json）に文字パラメータの値があれば、ワークスペースの変数にするかを聞く（仕様書 12 章）。

import { ReactFlowProvider } from "@xyflow/react";
import { useEffect, useState } from "react";
import { parseDiagram } from "../diagram/core/model/serialize";
import type { Diagram } from "../diagram/core/model/types";
import { DEFAULT_FILE_NAME, readFile, type DiagramFile } from "../diagram/io/file";
import { Editor } from "../diagram/ui/Editor";
import { tr } from "../i18n";
import type { MovedFile } from "./DocumentArea";

export const EMPTY_DIAGRAM: Diagram = { version: 2, nodes: [], wires: [] };

// saved: ファイルに保存してある図（復旧した図のときだけ。diagram との違いが、保存していない変更になる）
type Loaded = { diagram: Diagram; saved?: Diagram; file: DiagramFile } | { error: string };

// 異常終了から復旧した図があれば、それを出し、ファイルの図を「保存してある図」にする（読めなければファイルの図のまま）
function withRecovered(diagram: Diagram, file: DiagramFile, recovered?: string): Loaded {
  if (recovered === undefined) return { diagram, file };
  try {
    return { diagram: parseDiagram(recovered), saved: diagram, file };
  } catch {
    return { diagram, file };
  }
}

type Props = {
  // 開いたファイル（なければ新しい図）
  source?: string;
  // 現在のフォルダ（まだ保存先のない図の、保存のダイアログを開く場所）
  cwd: string;
  // 使っているペインで選んでいるか（ショートカットを受ける）と、見えているか
  active: boolean;
  visible: boolean;
  onDirtyChange: (dirty: boolean) => void;
  onFileChange: (file: DiagramFile) => void;
  // loop-canvas の図の文字パラメータの値（ワークスペースに入れるか聞く）
  onParameters: (values: Record<string, number>) => void;
  // ワークスペースが変わるたびに増える数と、黙って実行する文（伝達関数のパネルで使う）
  workspaceVersion: number;
  onEval: (code: string) => Promise<string | undefined>;
  // 図をシミュレーションする。書き出した変数の名前を返す
  onSimulate: (diagram: string, file: string | null, dir: string) => Promise<string[]>;
  // 図を保存した（ほかの図の中身の図かもしれないので、数値の形を求め直す合図にする）
  onSaved: () => void;
  // 図のファイルを文書のタブで開く（ブロックの中身の図）
  onOpenDiagram: (path: string) => void;
  // ファイルを移したら、移した先
  moved?: MovedFile;
  // 復旧用のファイルの鍵（文書の ID）と、異常終了から復旧した図（あれば、ファイルの図の代わりに出し、保存していない変更にする）
  recoveryKey: string;
  recovered?: string;
};

export function DiagramDocument({ source, cwd, active, visible, onDirtyChange, onFileChange, onParameters, workspaceVersion, onEval, onSimulate, onSaved, onOpenDiagram, moved, recoveryKey, recovered }: Props) {
  const [loaded, setLoaded] = useState<Loaded | undefined>(() => (source ? undefined : withRecovered(EMPTY_DIAGRAM, { name: DEFAULT_FILE_NAME, dir: cwd }, recovered)));

  useEffect(() => {
    if (!source) return;
    let cancelled = false;
    readFile(source)
      .then(({ text, file }) => {
        if (cancelled) return;
        const diagram = parseDiagram(text);
        setLoaded(withRecovered(diagram, file, recovered));
        if (/\.json$/i.test(source) && diagram.parameters && Object.keys(diagram.parameters).length > 0) onParameters(diagram.parameters);
      })
      .catch((error: unknown) => !cancelled && setLoaded({ error: error instanceof Error ? error.message : String(error) }));
    return () => {
      cancelled = true;
    };
    // 開いたファイルは変わらない（別のファイルは別の文書として開く）
  }, [source]);

  if (!loaded) return <div className="ml-doc-message">{tr("読み込んでいます…", "Loading…")}</div>;
  if ("error" in loaded) return <div className="ml-doc-message ml-doc-error">{loaded.error}</div>;
  return (
    <div className="lc-panes">
      <ReactFlowProvider>
        <Editor
          initialDiagram={loaded.diagram}
          initialSaved={loaded.saved}
          initialFile={loaded.file}
          moved={moved}
          recoveryKey={recoveryKey}
          folder={cwd}
          active={active}
          visible={visible}
          onDirtyChange={onDirtyChange}
          onFileChange={onFileChange}
          workspaceVersion={workspaceVersion}
          onEval={onEval}
          onSimulate={onSimulate}
          onSaved={onSaved}
          onOpenDiagram={onOpenDiagram}
        />
      </ReactFlowProvider>
    </div>
  );
}

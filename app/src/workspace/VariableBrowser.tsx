// 変数ブラウザ。ワークスペースの変数を名前の順に並べる。ダブルクリックで行列エディタに開き、
// 右クリックで名前の変更・複製・グラフに描く・MAT に保存・削除（コンソールでコマンドとして実行し、何をしたかを残す）。
// 値が変わった行は短い間だけ強調する（行の key に値を含め、変わった行だけを作り直して、出るときの動きで強調する）。

import { useState, type MouseEvent } from "react";
import type { VarInfo } from "../backend";
import { ContextMenu, type MenuState } from "../common/ContextMenu";

type Props = {
  variables: VarInfo[];
  onOpen: (name: string) => void;
  // コンソールでコマンドを実行する
  onRun: (code: string) => void;
};

const IDENTIFIER = /^[A-Za-z]\w*$/;

export function VariableBrowser({ variables, onOpen, onRun }: Props) {
  const [menu, setMenu] = useState<MenuState>();

  const askName = (title: string, initial: string): string | undefined => {
    const name = window.prompt(title, initial)?.trim();
    if (!name) return undefined;
    if (!IDENTIFIER.test(name)) {
      window.alert(`「${name}」は変数の名前に使えません（英字で始まる英数字と _）。`);
      return undefined;
    }
    return name;
  };

  const showMenu = (event: MouseEvent, v: VarInfo) => {
    event.preventDefault();
    const numeric = v.class === "double" || v.class === "logical";
    setMenu({
      x: event.clientX,
      y: event.clientY,
      items: [
        { label: "開く", onSelect: () => onOpen(v.name) },
        {
          label: "名前の変更",
          onSelect: () => {
            const name = askName("新しい名前", v.name);
            if (name && name !== v.name) onRun(`${name} = ${v.name}; clear ${v.name}`);
          },
        },
        {
          label: "複製",
          onSelect: () => {
            const name = askName("複製の名前", `${v.name}_copy`);
            if (name) onRun(`${name} = ${v.name};`);
          },
        },
        { label: "グラフに描く", onSelect: () => onRun(`figure; plot(${v.name})`), disabled: !numeric },
        {
          label: "MAT に保存…",
          onSelect: () => {
            const file = window.prompt("保存するファイルの名前（現在のフォルダ）", `${v.name}.mat`)?.trim();
            if (file) onRun(`save('${file.replace(/'/g, "''")}', '${v.name}')`);
          },
        },
        "separator",
        { label: "削除", onSelect: () => onRun(`clear ${v.name}`), danger: true },
      ],
    });
  };

  return (
    <section className="ml-panel">
      <div className="ml-panel-header">ワークスペース</div>
      {variables.length === 0 ? (
        <p className="ml-empty">
          変数はまだありません。コンソールで <code>x = 1</code> のように代入すると、ここに出ます。
        </p>
      ) : (
        <div className="ml-table-scroll">
          <table className="ml-vars">
            <colgroup>
              <col className="ml-col-name" />
              <col className="ml-col-value" />
              <col className="ml-col-size" />
              <col className="ml-col-class" />
            </colgroup>
            <thead>
              <tr>
                <th scope="col">名前</th>
                <th scope="col">値</th>
                <th scope="col">大きさ</th>
                <th scope="col">型</th>
              </tr>
            </thead>
            <tbody>
              {variables.map((v) => (
                <tr
                  key={[v.name, v.class, v.size, v.value].join("\u0000")}
                  onDoubleClick={() => onOpen(v.name)}
                  onContextMenu={(e) => showMenu(e, v)}
                  title="ダブルクリックで開く。右クリックでほかの操作"
                >
                  <td className="ml-mono" title={v.name}>
                    {v.name}
                  </td>
                  <td className="ml-mono" title={v.value}>
                    {v.value}
                  </td>
                  <td>{v.size}</td>
                  <td>{v.class}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {menu && <ContextMenu menu={menu} onClose={() => setMenu(undefined)} />}
    </section>
  );
}

// 変数ブラウザ。ワークスペースの変数を名前の順に並べる。ダブルクリックで行列エディタに開き、
// 右クリックで名前の変更・複製・グラフに描く・MAT に保存・削除（コンソールでコマンドとして実行し、何をしたかを残す）。
// 値が変わった行は短い間だけ強調する（行の key に値を含め、変わった行だけを作り直して、出るときの動きで強調する）。

import { useState, type MouseEvent } from "react";
import type { VarInfo } from "../backend";
import { ContextMenu, type MenuState } from "../common/ContextMenu";
import { tr, useLang } from "../i18n";
import { alertDialog } from "../common/dialogs";

type Props = {
  variables: VarInfo[];
  onOpen: (name: string) => void;
  // コンソールでコマンドを実行する
  onRun: (code: string) => void;
};

const IDENTIFIER = /^[A-Za-z]\w*$/;

export function VariableBrowser({ variables, onOpen, onRun }: Props) {
  useLang();
  const [menu, setMenu] = useState<MenuState>();

  const askName = (title: string, initial: string): string | undefined => {
    const name = window.prompt(title, initial)?.trim();
    if (!name) return undefined;
    if (!IDENTIFIER.test(name)) {
      void alertDialog(tr(`「${name}」は変数の名前に使えません（英字で始まる英数字と _）。`, `"${name}" cannot be a variable name (use letters, digits and _, starting with a letter).`));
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
        { label: tr("開く", "Open"), onSelect: () => onOpen(v.name) },
        {
          label: tr("名前の変更", "Rename"),
          onSelect: () => {
            const name = askName(tr("新しい名前", "New name"), v.name);
            if (name && name !== v.name) onRun(`${name} = ${v.name}; clear ${v.name}`);
          },
        },
        {
          label: tr("複製", "Duplicate"),
          onSelect: () => {
            const name = askName(tr("複製の名前", "Name of the copy"), `${v.name}_copy`);
            if (name) onRun(`${name} = ${v.name};`);
          },
        },
        { label: tr("グラフに描く", "Plot"), onSelect: () => onRun(`figure; plot(${v.name})`), disabled: !numeric },
        {
          label: tr("MAT に保存…", "Save to MAT…"),
          onSelect: () => {
            const file = window.prompt(tr("保存するファイルの名前（現在のフォルダ）", "File name to save to (in the current folder)"), `${v.name}.mat`)?.trim();
            if (file) onRun(`save('${file.replace(/'/g, "''")}', '${v.name}')`);
          },
        },
        "separator",
        { label: tr("削除", "Delete"), onSelect: () => onRun(`clear ${v.name}`), danger: true },
      ],
    });
  };

  return (
    <section className="ml-panel">
      <div className="ml-panel-header">{tr("ワークスペース", "Workspace")}</div>
      {variables.length === 0 ? (
        <p className="ml-empty">
          {tr("変数はまだありません。コンソールで ", "No variables yet. Assign one in the console, like ")}
          <code>x = 1</code>
          {tr(" のように代入すると、ここに出ます。", ", and it appears here.")}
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
                <th scope="col">{tr("名前", "Name")}</th>
                <th scope="col">{tr("値", "Value")}</th>
                <th scope="col">{tr("大きさ", "Size")}</th>
                <th scope="col">{tr("型", "Class")}</th>
              </tr>
            </thead>
            <tbody>
              {variables.map((v) => (
                <tr
                  key={[v.name, v.class, v.size, v.value].join("\u0000")}
                  onDoubleClick={() => onOpen(v.name)}
                  onContextMenu={(e) => showMenu(e, v)}
                  title={tr("ダブルクリックで開く。右クリックでほかの操作", "Double-click to open. Right-click for more")}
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

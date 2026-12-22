// 変数ブラウザ。ワークスペースの変数を名前の順に並べる。
// 値が変わった行は短い間だけ強調する（行の key に値を含め、変わった行だけを作り直して、出るときの動きで強調する）。

import type { VarInfo } from "../backend";

export function VariableBrowser({ variables }: { variables: VarInfo[] }) {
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
                <tr key={[v.name, v.class, v.size, v.value].join("\u0000")}>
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
    </section>
  );
}

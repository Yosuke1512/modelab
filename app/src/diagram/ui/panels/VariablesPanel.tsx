// 画面左下の、図の中の変数（文字パラメータ）の一覧表。値はここで変えられる。
// 応答パネルと違い、選んでいる伝達関数に関わらず、図の中のすべてのブロックの変数を出す。

import { useMemo, useRef, useState } from "react";
import { parameterOf, setParameter } from "../../core/model/edit";
import type { Diagram } from "../../core/model/types";
import { parameterUses } from "../../core/parameters";
import { MathLabel } from "../math/MathLabel";
import { Tex } from "../math/Tex";
import type { DiagramActions } from "../state/useDiagramHistory";

type Props = { diagram: Diagram; actions: DiagramActions };

export function VariablesPanel({ diagram, actions }: Props) {
  const uses = useMemo(() => parameterUses(diagram), [diagram]);
  return (
    <section className="lc-variables" aria-label="変数">
      <h2 className="lc-variables-title">変数</h2>
      {uses.length === 0 ? (
        <p className="lc-tree-note">ブロックの式や記号に使った変数が、ここに並びます</p>
      ) : (
        <div className="lc-variables-body">
          <table>
            <thead>
              <tr>
                <th scope="col">変数</th>
                <th scope="col">値</th>
                <th scope="col">ブロック</th>
              </tr>
            </thead>
            <tbody>
              {uses.map(({ name, tex, symbols }) => (
                <tr key={name}>
                  <th scope="row">
                    <Tex tex={tex} size={14} />
                  </th>
                  <td>
                    <ValueInput
                      name={name}
                      value={parameterOf(diagram, name)}
                      onCommit={(value) => actions.apply((d) => setParameter(d, name, value))}
                    />
                  </td>
                  <td>
                    <span className="lc-variables-blocks">
                      {symbols.map((symbol) => (
                        <MathLabel key={symbol} text={symbol} size={13} />
                      ))}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}

// フォーカスが外れるか Enter で確定し、Esc で取り消す。数値として読めない入力は、確定せずに元の値に戻す
function ValueInput({ name, value, onCommit }: { name: string; value: number; onCommit: (value: number) => void }) {
  const [draft, setDraft] = useState<string>();
  const cancelled = useRef(false);
  const valid = draft === undefined || (draft.trim() !== "" && Number.isFinite(Number(draft)));
  return (
    <input
      inputMode="decimal"
      aria-label={`${name} の値`}
      aria-invalid={!valid}
      title={valid ? undefined : "数値を入れてください"}
      value={draft ?? String(value)}
      onChange={(event) => setDraft(event.currentTarget.value)}
      onBlur={() => {
        if (!cancelled.current && draft !== undefined && valid) onCommit(Number(draft));
        cancelled.current = false;
        setDraft(undefined);
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") cancelled.current = true;
        if (event.key === "Enter" || event.key === "Escape") event.currentTarget.blur();
      }}
    />
  );
}

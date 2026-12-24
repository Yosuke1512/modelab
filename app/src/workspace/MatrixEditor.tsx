// 行列エディタ。変数を表で見て、セルを直す。大きな行列は見えている部分だけを読んで描く。
// セルをダブルクリックか Enter で直し（数式も書ける）、範囲を選んで Ctrl+C でタブ区切りの文字に、
// Ctrl+V で Excel などからの貼り付け。最後の行と列の外のセルに書くと、行列が広がる。

import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { variableSlice, type VariableSlice } from "../backend";
import { cellStatement, parseTsv, pasteStatement, toTsv } from "./grid";
import { tr, useLang } from "../i18n";

type Props = {
  name: string;
  active: boolean;
  // 実行のたびに増える（変数が変わったかもしれないので読み直す）
  version: number;
  // 黙って実行する（エラーがあれば、その文を返す）
  onEval: (code: string) => Promise<string | undefined>;
};

const ROW_HEIGHT = 26;
const COL_WIDTH = 96;
const HEADER_WIDTH = 56;
// 見えている範囲の外も、少し多めに読んでおく
const MARGIN = 20;

type Cell = { r: number; c: number };

export function MatrixEditor({ name, active, version, onEval }: Props) {
  useLang();
  const scroller = useRef<HTMLDivElement>(null);
  const [slice, setSlice] = useState<VariableSlice | null>();
  const [view, setView] = useState({ top: 0, left: 0, width: 800, height: 400 });
  const [cursor, setCursor] = useState<Cell>({ r: 0, c: 0 });
  const [anchor, setAnchor] = useState<Cell>({ r: 0, c: 0 });
  const [editing, setEditing] = useState<{ cell: Cell; text: string }>();
  const [message, setMessage] = useState<string>();

  const firstRow = Math.max(0, Math.floor(view.top / ROW_HEIGHT) - MARGIN);
  const firstCol = Math.max(0, Math.floor(view.left / COL_WIDTH) - MARGIN);
  const visibleRows = Math.ceil(view.height / ROW_HEIGHT) + 2 * MARGIN;
  const visibleCols = Math.ceil(view.width / COL_WIDTH) + 2 * MARGIN;

  useEffect(() => {
    let disposed = false;
    void variableSlice(name, firstRow, firstCol, visibleRows, visibleCols).then((s) => !disposed && setSlice(s));
    return () => {
      disposed = true;
    };
  }, [name, version, firstRow, firstCol, visibleRows, visibleCols]);

  useEffect(() => {
    const element = scroller.current;
    if (!element) return;
    const update = () => setView({ top: element.scrollTop, left: element.scrollLeft, width: element.clientWidth, height: element.clientHeight });
    update();
    const observer = new ResizeObserver(update);
    observer.observe(element);
    element.addEventListener("scroll", update);
    return () => {
      observer.disconnect();
      element.removeEventListener("scroll", update);
    };
  }, [slice === undefined]);

  useEffect(() => {
    // 表の中の入力欄を押してこのペインに移ったときは、そこから奪わない
    if (active && !scroller.current?.contains(document.activeElement)) scroller.current?.focus();
  }, [active]);

  if (slice === undefined) return <p className="ml-empty">{tr("読み込んでいます…", "Loading…")}</p>;
  if (slice === null) return <p className="ml-empty">{tr(`変数「${name}」はありません。`, `There is no variable "${name}".`)}</p>;

  const header = (
    <div className="ml-matrix-header">
      <span className="ml-mono">{name}</span>
      <span>
        {slice.rows}×{slice.cols} {slice.class}
        {slice.complex ? tr("（複素数）", " (complex)") : ""}
      </span>
      {message && <span className="ml-matrix-message">{message}</span>}
    </div>
  );

  if (slice.text !== null || !slice.editable) {
    return (
      <div className="ml-matrix">
        {header}
        <pre className="ml-matrix-text">{slice.text}</pre>
      </div>
    );
  }

  // 1 行・1 列ぶん外まで描き、そこに書くと行列が広がる
  const totalRows = slice.rows + 1;
  const totalCols = slice.cols + 1;
  const cellAt = (r: number, c: number): string | undefined => slice.cells[r - slice.row]?.[c - slice.col];

  const range = {
    r0: Math.min(cursor.r, anchor.r),
    r1: Math.max(cursor.r, anchor.r),
    c0: Math.min(cursor.c, anchor.c),
    c1: Math.max(cursor.c, anchor.c),
  };
  const inRange = (r: number, c: number) => r >= range.r0 && r <= range.r1 && c >= range.c0 && c <= range.c1;

  const commit = async (cell: Cell, text: string) => {
    setEditing(undefined);
    const error = await onEval(cellStatement(name, cell.r, cell.c, text));
    setMessage(error);
    scroller.current?.focus();
  };

  const move = (dr: number, dc: number, extend: boolean) => {
    const next = { r: Math.min(Math.max(cursor.r + dr, 0), totalRows - 1), c: Math.min(Math.max(cursor.c + dc, 0), totalCols - 1) };
    setCursor(next);
    if (!extend) setAnchor(next);
    // カーソルが見えるように送る
    const element = scroller.current;
    if (!element) return;
    const top = next.r * ROW_HEIGHT;
    const left = next.c * COL_WIDTH;
    if (top < element.scrollTop) element.scrollTop = top;
    if (top + 2 * ROW_HEIGHT > element.scrollTop + element.clientHeight) element.scrollTop = top + 2 * ROW_HEIGHT - element.clientHeight;
    if (left < element.scrollLeft) element.scrollLeft = left;
    if (left + HEADER_WIDTH + COL_WIDTH > element.scrollLeft + element.clientWidth) element.scrollLeft = left + HEADER_WIDTH + COL_WIDTH - element.clientWidth;
  };

  const copy = async () => {
    const rows = range.r1 - range.r0 + 1;
    const cols = range.c1 - range.c0 + 1;
    const part = await variableSlice(name, range.r0, range.c0, rows, cols);
    if (part) await navigator.clipboard.writeText(toTsv(part.cells));
    setMessage(tr(`${rows}×${cols} をコピーしました。`, `Copied ${rows}×${cols}.`));
  };

  const paste = async () => {
    const text = await navigator.clipboard.readText();
    const result = pasteStatement(name, cursor.r, cursor.c, parseTsv(text));
    if ("error" in result) {
      setMessage(result.error);
      return;
    }
    setMessage(await onEval(result.code));
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (editing) return;
    const extend = event.shiftKey;
    const keys: Record<string, [number, number]> = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] };
    if (keys[event.key]) {
      event.preventDefault();
      move(...keys[event.key], extend);
    } else if (event.key === "Enter" || event.key === "F2") {
      event.preventDefault();
      setEditing({ cell: cursor, text: cellAt(cursor.r, cursor.c) ?? "" });
    } else if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      void commit(cursor, "0");
    } else if ((event.ctrlKey || event.metaKey) && event.key === "c") {
      event.preventDefault();
      void copy();
    } else if ((event.ctrlKey || event.metaKey) && event.key === "v") {
      event.preventDefault();
      void paste();
    } else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
      // 打ち始めたら、そのセルを書き換える
      event.preventDefault();
      setEditing({ cell: cursor, text: event.key });
    }
  };

  const rows: number[] = [];
  for (let r = firstRow; r < Math.min(totalRows, firstRow + visibleRows); r++) rows.push(r);
  const cols: number[] = [];
  for (let c = firstCol; c < Math.min(totalCols, firstCol + visibleCols); c++) cols.push(c);

  return (
    <div className="ml-matrix">
      {header}
      <div className="ml-matrix-scroll" ref={scroller} tabIndex={0} onKeyDown={onKeyDown} aria-label={tr(`${name} の表`, `Table of ${name}`)}>
        <div className="ml-matrix-canvas" style={{ width: HEADER_WIDTH + totalCols * COL_WIDTH, height: (totalRows + 1) * ROW_HEIGHT }}>
          {/* 列の番号 */}
          {cols.map((c) => (
            <div key={`h${c}`} className="ml-matrix-colhead" style={{ left: HEADER_WIDTH + c * COL_WIDTH, top: view.top, width: COL_WIDTH }}>
              {c + 1}
            </div>
          ))}
          {/* 行の番号 */}
          {rows.map((r) => (
            <div key={`r${r}`} className="ml-matrix-rowhead" style={{ top: (r + 1) * ROW_HEIGHT, left: view.left, width: HEADER_WIDTH }}>
              {r + 1}
            </div>
          ))}
          <div className="ml-matrix-corner" style={{ left: view.left, top: view.top, width: HEADER_WIDTH }} />
          {rows.flatMap((r) =>
            cols.map((c) => {
              const outside = r >= slice.rows || c >= slice.cols;
              const isCursor = cursor.r === r && cursor.c === c;
              const className = [
                "ml-matrix-cell",
                outside && "ml-matrix-cell--outside",
                inRange(r, c) && "ml-matrix-cell--selected",
                isCursor && "ml-matrix-cell--cursor",
              ]
                .filter(Boolean)
                .join(" ");
              const style = { left: HEADER_WIDTH + c * COL_WIDTH, top: (r + 1) * ROW_HEIGHT, width: COL_WIDTH };
              if (editing && editing.cell.r === r && editing.cell.c === c) {
                return (
                  <input
                    key={`${r},${c}`}
                    className="ml-matrix-input"
                    style={style}
                    autoFocus
                    value={editing.text}
                    onChange={(e) => setEditing({ cell: editing.cell, text: e.target.value })}
                    onBlur={() => setEditing(undefined)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.preventDefault();
                        void commit(editing.cell, editing.text).then(() => move(1, 0, false));
                      } else if (e.key === "Escape") {
                        e.preventDefault();
                        setEditing(undefined);
                        scroller.current?.focus();
                      }
                    }}
                  />
                );
              }
              return (
                <div
                  key={`${r},${c}`}
                  className={className}
                  style={style}
                  onMouseDown={(e) => {
                    const cell = { r, c };
                    setCursor(cell);
                    if (!e.shiftKey) setAnchor(cell);
                  }}
                  onDoubleClick={() => setEditing({ cell: { r, c }, text: cellAt(r, c) ?? "" })}
                >
                  {outside ? "" : (cellAt(r, c) ?? "")}
                </div>
              );
            }),
          )}
        </div>
      </div>
    </div>
  );
}

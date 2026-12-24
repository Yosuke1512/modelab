import { expect, it } from "vitest";
import type { FigureView } from "../backend";
import { removeFigure, upsertFigure, type Figures } from "./figures";

const figure = (id: number, revision: number): FigureView => ({ id, revision, rows: 1, cols: 1, axes: [], current: 0, digits: null, digitsSet: 0 });

it("図を入れる・変える・消す。古い図では上書きしない", () => {
  const figures = [figure(2, 1), figure(1, 2), figure(2, 3)].reduce(upsertFigure, new Map() as Figures);
  expect([...figures.values()].map((f) => [f.id, f.revision])).toEqual([
    [2, 3],
    [1, 2],
  ]);
  expect(upsertFigure(figures, figure(1, 1))).toBe(figures);
  expect([...removeFigure(figures, 2).keys()]).toEqual([1]);
  expect(removeFigure(figures, 9)).toBe(figures);
});

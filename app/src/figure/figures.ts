// 開いている図の中身。Rust の側からの知らせ（figure-updated、figure-closed）で変わる。タブの並びは App.tsx が持つ。

import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { listenFigureExports } from "./exportRequests";
import { closeFigure, listFigures, type FigureView } from "../backend";

export type Figures = ReadonlyMap<number, FigureView>;

/** 新しい・変わった図を入れる。読み込みと知らせが前後しても、古い図では上書きしない */
export function upsertFigure(figures: Figures, next: FigureView): Figures {
  const prev = figures.get(next.id);
  return prev && prev.revision >= next.revision ? figures : new Map(figures).set(next.id, next);
}

export function removeFigure(figures: Figures, id: number): Figures {
  if (!figures.has(id)) return figures;
  const next = new Map(figures);
  next.delete(id);
  return next;
}

type Handlers = { onUpdated: (id: number) => void; onClosed: (id: number) => void };

export function useFigures(handlers: Handlers) {
  const [figures, setFigures] = useState<Figures>(new Map());
  const latest = useRef(handlers);
  latest.current = handlers;

  useEffect(() => {
    let disposed = false;
    const accept = (figure: FigureView) => {
      if (disposed) return;
      setFigures((prev) => upsertFigure(prev, figure));
      latest.current.onUpdated(figure.id);
    };
    const updated = listen<FigureView>("figure-updated", ({ payload }) => accept(payload));
    const closed = listen<number>("figure-closed", ({ payload }) => {
      setFigures((prev) => removeFigure(prev, payload));
      latest.current.onClosed(payload);
    });
    // 画面を読み直したとき（開発中）は、もうある図を出す
    void Promise.all([updated, closed])
      .then(listFigures)
      .then((list) => [...list].sort((a, b) => a.id - b.id).forEach(accept));
    return () => {
      disposed = true;
      void updated.then((off) => off());
      void closed.then((off) => off());
    };
  }, []);

  useEffect(listenFigureExports, []);

  // 手で閉じたら、インタプリタからも図を消す（次の plot は新しい図に描く）
  const close = useCallback((id: number) => {
    setFigures((prev) => removeFigure(prev, id));
    void closeFigure(id);
  }, []);
  return { figures, close };
}

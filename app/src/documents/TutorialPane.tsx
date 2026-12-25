// チュートリアルのタブ。ネットにつながっていなくても読めるように、文書はアプリに入れておく

import { useMemo, useRef } from "react";
import source from "../../../docs/tutorial.md?raw";
import { tr } from "../i18n";
import { tutorialHtml } from "./tutorialHtml";

export function TutorialPane({ onOpenSample }: { onOpenSample: (name: string) => void }) {
  const { html, chapters } = useMemo(() => tutorialHtml(source), []);
  const body = useRef<HTMLDivElement>(null);
  return (
    <div className="ml-tutorial" lang="ja">
      <nav className="ml-tutorial-chapters" aria-label={tr("チュートリアルの目次", "Tutorial contents")}>
        {chapters.map(({ id, title }) => (
          <button key={id} type="button" onClick={() => body.current?.querySelector(`#${id}`)?.scrollIntoView()}>
            {title}
          </button>
        ))}
      </nav>
      <div
        ref={body}
        className="ml-tutorial-body"
        tabIndex={-1}
        onClick={(e) => {
          const name = (e.target as HTMLElement).closest<HTMLElement>("[data-sample]")?.dataset.sample;
          if (name) onOpenSample(name);
        }}
      >
        {/* 目次を押しても本文を作り直さない（html は変わらない） */}
        <article dangerouslySetInnerHTML={{ __html: html }} />
      </div>
    </div>
  );
}

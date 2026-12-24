// シミュレーションの実行中に、図の上に重ねて出す表示（経過時間と停止ボタン）。

import { useEffect, useState } from "react";
import { tr, useLang } from "../../i18n";

// すぐ終わるときは、ちらつかないように出さない
const SHOW_AFTER_MS = 150;

export function SimulationBanner({ onStop }: { onStop: () => void }) {
  useLang();
  const [elapsed, setElapsed] = useState<number>();
  const [stopping, setStopping] = useState(false);
  useEffect(() => {
    const start = performance.now();
    const tick = () => setElapsed((performance.now() - start) / 1000);
    const first = setTimeout(tick, SHOW_AFTER_MS);
    const timer = setInterval(tick, 1000);
    return () => {
      clearTimeout(first);
      clearInterval(timer);
    };
  }, []);
  if (elapsed === undefined) return null;
  return (
    <div className="lc-simulating">
      <div className="lc-simulating-bar" />
      <div className="lc-simulating-card">
        <span className="lc-spinner" aria-hidden />
        <span role="status">{stopping ? tr("停止しています…", "Stopping…") : tr("シミュレーション中…", "Simulating…")}</span>
        <span className="lc-simulating-time">{tr(`${Math.floor(elapsed)} 秒`, `${Math.floor(elapsed)} s`)}</span>
        <button
          type="button"
          disabled={stopping}
          onClick={() => {
            setStopping(true);
            onStop();
          }}
        >
          {tr("停止", "Stop")}
        </button>
      </div>
    </div>
  );
}

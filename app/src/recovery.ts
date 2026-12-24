// 異常終了からの復旧（仕様書 13.2）。保存していないスクリプトと図の中身を、変えてから少し間を置いて復旧用のファイルに書く
// （app/src-tauri/src/recovery.rs）。保存したり、文書を閉じたりしたら消す。普通に終わったときは Rust の側で全部消す。
// 残っていたら、次に起動したときに復旧するか聞く（App.tsx）。

import { removeRecovery, writeRecovery, type RecoveryEntry } from "./backend";

// 変えてから書くまでの間（続けて変えている間は待つ）
const DELAY_MS = 2000;

export type RecoveryContent = Omit<RecoveryEntry, "key" | "savedAt">;

export type RecoveryWriter = {
  /** 保存していない中身を、少し間を置いて書く（snapshot は書くときに呼ぶ） */
  schedule: (snapshot: () => RecoveryContent) => void;
  /** 保存した・閉じた（復旧用のファイルは要らない） */
  discard: () => void;
};

export function recoveryWriter(key: string): RecoveryWriter {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let written = false;
  return {
    schedule(snapshot) {
      clearTimeout(timer);
      timer = setTimeout(() => {
        written = true;
        void writeRecovery({ ...snapshot(), key, savedAt: Date.now() }).catch(() => {});
      }, DELAY_MS);
    },
    discard() {
      clearTimeout(timer);
      if (!written) return;
      written = false;
      void removeRecovery(key).catch(() => {});
    },
  };
}

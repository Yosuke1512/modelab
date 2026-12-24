// 確認と知らせの窓（Tauri のダイアログ）。
// Tauri のダイアログのプラグインは window.confirm を非同期の関数（Promise を返す）に置き換えるので、
// if (!window.confirm(…)) のようには使えない（いつも真になり、聞かずに進んでしまう）。ここの関数を await して使う。

import { ask, message } from "@tauri-apps/plugin-dialog";
import { tr } from "../i18n";

/** はい・いいえを聞く。窓を出せなければ false（消す・上書きするなどの操作をしない側） */
export async function confirmDialog(text: string, labels: { ok?: string; cancel?: string } = {}): Promise<boolean> {
  try {
    return await ask(text, { title: "modelab", kind: "warning", okLabel: labels.ok ?? tr("はい", "Yes"), cancelLabel: labels.cancel ?? tr("いいえ", "No") });
  } catch (error) {
    console.error(error);
    return false;
  }
}

/** エラーなどを知らせる（窓を閉じるまで待てる） */
export async function alertDialog(text: string): Promise<void> {
  try {
    await message(text, { title: "modelab", kind: "error" });
  } catch (error) {
    console.error(text, error);
  }
}

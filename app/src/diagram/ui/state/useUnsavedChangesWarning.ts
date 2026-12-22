import { useEffect } from "react";

// 保存していない変更があるときに、タブを閉じる・再読み込みする前にブラウザの確認を出す。
// 確認の文面はブラウザが決める（独自の文面は表示されない）
export function useUnsavedChangesWarning(dirty: boolean) {
  useEffect(() => {
    if (!dirty) return;
    const onBeforeUnload = (event: BeforeUnloadEvent) => {
      event.preventDefault();
      // 古いブラウザ（Chrome 118 以前など）は returnValue を設定しないと確認を出さない
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  }, [dirty]);
}

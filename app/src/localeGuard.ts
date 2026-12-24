// WSL などで LANG=C のとき、WebKitGTK の navigator.language は "C" になる。
// uPlot は読み込んだ時点で Intl.NumberFormat(navigator.language) を作るが、"C" は言語タグとして不正なので例外になり、
// 画面の読み込みがすべて止まる。そこで、uPlot などを読み込む前に、不正な言語タグを既定の言語に差し替える。
// （main.tsx で最初に import する）

const FALLBACK = "en-US";

export function isValidLocale(tag: string): boolean {
  try {
    new Intl.NumberFormat(tag);
    return true;
  } catch {
    return false;
  }
}

/** 不正な言語タグを差し替えたか（OS の言語が分からない。表示の言語の既定を決めるのに使う） */
export const localeSubstituted = typeof navigator !== "undefined" && !isValidLocale(navigator.language);

if (localeSubstituted) {
  const languages = navigator.languages.filter(isValidLocale);
  Object.defineProperty(navigator, "language", { configurable: true, get: () => languages[0] ?? FALLBACK });
  Object.defineProperty(navigator, "languages", { configurable: true, get: () => (languages.length > 0 ? languages : [FALLBACK]) });
}

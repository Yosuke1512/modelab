// 記号やラベルの文字列を TeX にする。
// 添字は "G_12" のように波括弧なしで書けるようにし、"\omega_n" のような TeX の書き方はそのまま通す。
export const labelToTex = (text: string): string => text.replace(/_([A-Za-z0-9]+)/g, "_{$1}");

import { labelToTex } from "../../core/tex/label";
import { Tex } from "./Tex";

// 記号やラベルの文字列を、数式として表示する
export function MathLabel({ text, size }: { text: string; size: number }) {
  return <Tex tex={labelToTex(text)} size={size} />;
}

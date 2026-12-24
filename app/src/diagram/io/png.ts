import type { SvgImage } from "./svg";
import { tr } from "../../i18n";

// SVG をブラウザで描画して PNG にする。scale 倍の解像度で出力する
export async function svgToPng(image: SvgImage, scale = 2): Promise<Blob> {
  const url = URL.createObjectURL(new Blob([image.svg], { type: "image/svg+xml" }));
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    const canvas = document.createElement("canvas");
    canvas.width = Math.ceil(image.width * scale);
    canvas.height = Math.ceil(image.height * scale);
    const context = canvas.getContext("2d");
    if (!context) throw new Error(tr("PNG の生成に失敗しました", "Failed to create the PNG"));
    context.drawImage(img, 0, 0, canvas.width, canvas.height);
    return await new Promise<Blob>((resolve, reject) =>
      canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error(tr("PNG の生成に失敗しました", "Failed to create the PNG")))), "image/png"),
    );
  } finally {
    URL.revokeObjectURL(url);
  }
}

// 配るライブラリのライセンスの一覧（THIRD-PARTY-LICENSES.txt）が、今の依存から作ったものか。
// 依存を変えたら node scripts/third-party-licenses.mjs で作り直す（Cargo.lock と app/pnpm-lock.yaml のハッシュで見分ける）

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";

const root = fileURLToPath(new URL("../..", import.meta.url));

it("ライセンスの一覧は、今の依存から作ったもの", () => {
  const hash = createHash("sha256");
  for (const file of ["Cargo.lock", "app/pnpm-lock.yaml"]) hash.update(readFileSync(join(root, file)));
  const recorded = /^lock-hash: ([0-9a-f]+)$/m.exec(readFileSync(join(root, "THIRD-PARTY-LICENSES.txt"), "utf8"))?.[1];
  expect(recorded, "依存が変わった。node scripts/third-party-licenses.mjs で THIRD-PARTY-LICENSES.txt を作り直す").toBe(hash.digest("hex"));
});

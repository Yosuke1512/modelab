import { expect, it } from "vitest";
import { isValidLocale } from "./localeGuard";

it("LANG=C のときの言語タグ「C」は不正とみなす", () => {
  expect(isValidLocale("C")).toBe(false);
  expect(isValidLocale("ja-JP")).toBe(true);
  expect(isValidLocale("en-US")).toBe(true);
});

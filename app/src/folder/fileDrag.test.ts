import { expect, it } from "vitest";
import { movedPath } from "../documents/movedPath";
import { breadcrumbs, canDrop } from "./fileDrag";

it("パスを上のフォルダからの並びにする", () => {
  const show = (path: string) => breadcrumbs(path).map((c) => `${c.label}|${c.path}`);
  expect(show("/home/a")).toEqual(["/|/", "home|/home", "a|/home/a"]);
  expect(show("C:\\Users\\a b")).toEqual(["C:\\|C:\\", "Users|C:\\Users", "a b|C:\\Users\\a b"]);
  expect(show("\\\\server\\share\\x")).toEqual(["\\\\server\\share\\|\\\\server\\share\\", "x|\\\\server\\share\\x"]);
  expect(show("/")).toEqual(["/|/"]);
});

it("今あるフォルダと、自分自身とその中には落とせない", () => {
  expect(canDrop("/w/a.m", "/w/sub")).toBe(true);
  expect(canDrop("/w/a.m", "/")).toBe(true);
  expect(canDrop("/w/a.m", "/w")).toBe(false);
  expect(canDrop("/w/sub", "/w/sub")).toBe(false);
  expect(canDrop("C:\\w\\sub", "C:\\w\\sub\\in")).toBe(false);
  expect(canDrop("/w/sub", "/w/sub2")).toBe(true);
});

it("移したファイルと、移したフォルダの中のファイルの、新しいパスを求める", () => {
  expect(movedPath("/w/a.m", [["/w/a.m", "/w/s/a.m"]])).toBe("/w/s/a.m");
  expect(movedPath("C:\\w\\d\\a.m", [["C:\\w\\d", "C:\\w\\e"]])).toBe("C:\\w\\e\\a.m");
  expect(movedPath("/w/ab.m", [["/w/a", "/w/b"]])).toBeUndefined();
  // 続けて移したら、順にたどる
  expect(movedPath("/a", [["/a", "/b"], ["/b", "/c"]])).toBe("/c");
});

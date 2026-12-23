import { describe, expect, it } from "vitest";
import { baseName, isDiagramPath, withDiagramExtension } from "./file";

describe("withDiagramExtension", () => {
  it("拡張子がなければ .mld を付ける", () => {
    expect(withDiagramExtension("feedback")).toBe("feedback.mld");
    expect(withDiagramExtension(" feedback.MLD ")).toBe("feedback.MLD");
  });

  it("空なら undefined", () => {
    expect(withDiagramExtension("  ")).toBeUndefined();
  });
});

describe("baseName / isDiagramPath", () => {
  it("拡張子を除く", () => {
    expect(baseName("feedback.mld")).toBe("feedback");
    expect(baseName("v1.2.json")).toBe("v1.2");
    expect(baseName(".mld")).toBe("diagram");
  });

  it("図のファイル（.mld と loop-canvas の .json）か", () => {
    expect(isDiagramPath("/a/loop.mld")).toBe(true);
    expect(isDiagramPath("C:\\a\\loop.JSON")).toBe(true);
    expect(isDiagramPath("/a/run.m")).toBe(false);
  });
});

describe("fileNameInFolder", () => {
  it("同じフォルダのファイル名だけを受け付け、.json を付ける", async () => {
    const { fileNameInFolder, suggestedSubsystemName } = await import("./folder");
    expect(fileNameInFolder("sub")).toBe("sub.json");
    expect(fileNameInFolder(" sub.json ")).toBe("sub.json");
    expect(fileNameInFolder("dir/sub.json")).toBeUndefined();
    expect(fileNameInFolder("..\\sub")).toBeUndefined();
    expect(fileNameInFolder(".hidden")).toBeUndefined();
    expect(fileNameInFolder("  ")).toBeUndefined();
    expect(fileNameInFolder("dir/")).toBeUndefined();
    expect(suggestedSubsystemName("G_{1}")).toBe("G_1.json");
    expect(suggestedSubsystemName("\\omega")).toBe("omega.json");
    expect(suggestedSubsystemName("{}")).toBe("subsystem.json");
  });
});

// フォルダのハンドルの代わり（名前 → 中身。中身がオブジェクトならフォルダ）
type Tree = { [name: string]: string | Tree };
const fakeFolder = (name: string, tree: Tree, path: string[] = []): FileSystemDirectoryHandle => {
  const handles = Object.entries(tree).map(([child, content]) =>
    typeof content === "string" ? { kind: "file", name: child, path: [...path, child] } : fakeFolder(child, content, [...path, child]),
  );
  return {
    kind: "directory",
    name,
    path,
    async *values() {
      yield* handles;
    },
    async getDirectoryHandle(child: string) {
      const found = handles.find((h) => h.name === child && h.kind === "directory");
      if (!found) throw new DOMException("not found", "NotFoundError");
      return found;
    },
    async resolve(handle: { path?: string[] }) {
      return handle.path ?? null;
    },
  } as unknown as FileSystemDirectoryHandle;
};

describe("listFolder", () => {
  it("フォルダを先に、図のファイルだけを名前の順に並べ、. で始まるものは出さない", async () => {
    const { listFolder } = await import("./folder");
    const root = fakeFolder("work", {
      "b.json": "",
      "a10.json": "",
      "a2.json": "",
      "notes.txt": "",
      "step.csv": "",
      ".git": {},
      ".hidden.json": "",
      sub: {},
      docs: {},
    });
    const entries = await listFolder(root);
    expect(entries.map((e) => `${e.kind}:${e.name}`)).toEqual([
      "directory:docs",
      "directory:sub",
      "file:a2.json",
      "file:a10.json",
      "file:b.json",
    ]);
  });
});

describe("folderOf", () => {
  it("作業フォルダの中のファイルがあるフォルダを返し、外のファイルなら undefined", async () => {
    const { folderOf } = await import("./folder");
    const root = fakeFolder("work", { "main.json": "", models: { motor: { "m.json": "" } } });
    const file = (path: string[] | null) => ({ kind: "file", name: path?.at(-1) ?? "x.json", path }) as unknown as FileSystemFileHandle;
    expect(await folderOf(root, file(["main.json"]))).toBe(root);
    expect((await folderOf(root, file(["models", "motor", "m.json"])))?.name).toBe("motor");
    expect(await folderOf(root, file(null))).toBeUndefined();
  });
});

describe("folderNameInFolder", () => {
  it("フォルダの名前を受け付ける（.json は付けない）", async () => {
    const { folderNameInFolder } = await import("./folder");
    expect(folderNameInFolder(" models ")).toBe("models");
    expect(folderNameInFolder("a/b")).toBeUndefined();
    expect(folderNameInFolder("a\\b")).toBeUndefined();
    expect(folderNameInFolder(".git")).toBeUndefined();
    expect(folderNameInFolder("  ")).toBeUndefined();
  });
});

describe("uniqueName", () => {
  it("ない名前ならそのまま、あれば -2, -3, ... を付ける（大文字と小文字は区別しない）", async () => {
    const { uniqueName } = await import("./folder");
    expect(uniqueName(new Set(["main.json"]), "motor.json")).toBe("motor.json");
    expect(uniqueName(new Set(["motor.json"]), "Motor.json")).toBe("Motor-2.json");
    expect(uniqueName(new Set(["motor.json", "motor-2.json"]), "motor.json")).toBe("motor-3.json");
  });
});

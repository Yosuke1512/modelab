// 配るアプリに入っているライブラリのライセンスの一覧（THIRD-PARTY-LICENSES.txt）を作る。
// MIT・Apache-2.0 などのライブラリは、配るときに著作権とライセンスの表示を付ける条件があるので、インストーラーに入れる
// （app/src-tauri/tauri.conf.json の bundle.resources）。
//
//   node scripts/third-party-licenses.mjs
//
// Rust のライブラリは cargo-about（cargo install --locked cargo-about。設定は about.toml。Windows 版と Linux 版の実行ファイルに入るものだけ）、
// 画面のライブラリは pnpm licenses（本番用の依存だけ）から集める。
// 依存を変えたら作り直す。Cargo.lock と app/pnpm-lock.yaml のハッシュを先頭に書き、作り直し忘れは画面のテストで分かる
// （app/src/thirdPartyLicenses.test.ts）。

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const OUTPUT = join(root, "THIRD-PARTY-LICENSES.txt");
const RULE = "=".repeat(78);
const LINE = "-".repeat(78);

/** Cargo.lock と app/pnpm-lock.yaml をまとめたハッシュ（テストと同じ計算） */
function lockHash(base = root) {
  const hash = createHash("sha256");
  for (const file of ["Cargo.lock", "app/pnpm-lock.yaml"]) hash.update(readFileSync(join(base, file)));
  return hash.digest("hex");
}

const run = (command, args, cwd) => execFileSync(command, args, { cwd, encoding: "utf8", maxBuffer: 256 * 1024 * 1024, stdio: ["ignore", "pipe", "inherit"] });

// 改行を LF にそろえ、末尾の空白と空行を除く
const tidy = (text) =>
  text
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => line.trimEnd())
    .join("\n")
    .trim();

function rustSection() {
  const report = JSON.parse(run("cargo", ["about", "generate", "--format", "json", "--manifest-path", "app/src-tauri/Cargo.toml"], root));
  const blocks = report.licenses
    .map((license) => {
      const users = [...new Set(license.used_by.map(({ crate }) => `${crate.name} ${crate.version}`))].sort();
      return { users, text: `${LINE}\n${license.name}\nUsed by: ${users.join(", ")}\n${LINE}\n\n${tidy(license.text)}\n` };
    })
    .sort((a, b) => a.users[0].localeCompare(b.users[0]));
  const crates = new Set(blocks.flatMap((b) => b.users));
  return { count: crates.size, text: blocks.map((b) => b.text).join("\n") };
}

// パッケージのフォルダにあるライセンスのファイル（LICENSE、LICENCE、COPYING、NOTICE）
function licenseFiles(dir) {
  return readdirSync(dir)
    .filter((name) => /^(licen[cs]e|copying|notice)([.-].*)?$/i.test(name))
    .sort()
    .map((name) => tidy(readFileSync(join(dir, name), "utf8")));
}

// ライセンスのファイルのない MIT のパッケージに入れる、標準の文
const MIT_TEMPLATE = (holder) => `MIT License

Copyright (c) ${holder}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

// ライセンスのファイルのないパッケージと、同じリポジトリでライセンスのファイルを持つパッケージ
// （react-compiler-runtime は React のリポジトリの中のパッケージ。React のリポジトリは facebook/react から react/react に移ったので、
// package.json のリポジトリの名前では見つからない）
const SAME_LICENSE_AS = { "react-compiler-runtime": "react" };

// package.json のリポジトリ（github.com/facebook/react の形）
function repositoryOf(dir) {
  const { repository } = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
  const url = typeof repository === "string" ? repository : repository?.url;
  return url?.replace(/^(git\+)?(https?|git|ssh):\/\/(git@)?/, "").replace(/\.git$/, "") ?? "";
}

function javascriptSection() {
  const report = JSON.parse(run("pnpm", ["licenses", "list", "--prod", "--json"], join(root, "app")));
  const packages = Object.entries(report).flatMap(([license, list]) =>
    list.flatMap((pkg) => pkg.versions.map((version, i) => ({ license, name: pkg.name, version, author: pkg.author, dir: pkg.paths[i] }))),
  );
  for (const pkg of packages) {
    pkg.texts = licenseFiles(pkg.dir);
    pkg.repository = repositoryOf(pkg.dir);
  }
  // ライセンスのファイルがなければ、同じリポジトリのパッケージ（react-compiler-runtime なら react）の文、それもなければ標準の文を使う
  const fallback = (pkg) => {
    const sibling = packages.find(
      (other) => other.texts.length > 0 && other.license === pkg.license && (other.name === SAME_LICENSE_AS[pkg.name] || (pkg.repository !== "" && other.repository === pkg.repository)),
    );
    if (sibling) return sibling.texts.join("\n\n");
    if (pkg.license === "Apache-2.0") return tidy(readFileSync(join(root, "LICENSE-APACHE"), "utf8"));
    if (pkg.license === "MIT") return MIT_TEMPLATE(pkg.author ?? `the ${pkg.name} authors`);
    throw new Error(`${pkg.name} ${pkg.version} にライセンスのファイルがなく、${pkg.license} の標準の文もありません`);
  };
  // 同じ文のライセンスは 1 つにまとめる
  const groups = new Map();
  for (const pkg of packages) {
    const text = pkg.texts.length > 0 ? pkg.texts.join("\n\n") : fallback(pkg);
    const key = `${pkg.license}\n${text}`;
    if (!groups.has(key)) groups.set(key, { license: pkg.license, text, users: [] });
    groups.get(key).users.push(`${pkg.name} ${pkg.version}`);
  }
  const blocks = [...groups.values()]
    .map((g) => ({ ...g, users: g.users.sort() }))
    .sort((a, b) => a.users[0].localeCompare(b.users[0]))
    .map((g) => `${LINE}\n${g.license}\nUsed by: ${g.users.join(", ")}\n${LINE}\n\n${g.text}\n`);
  return { count: packages.length, text: blocks.join("\n") };
}

const rust = rustSection();
const javascript = javascriptSection();
const output = `Third-party licenses for modelab
modelab に含まれるオープンソースのソフトウェアと、そのライセンス

modelab itself is licensed under MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE).
This file lists the open-source software included in modelab and their licenses.
The source code of the Rust crates is available from crates.io, and that of the JavaScript packages from npmjs.com.

Generated by scripts/third-party-licenses.mjs. Do not edit by hand.
lock-hash: ${lockHash()}

${RULE}
Rust crates (${rust.count})
${RULE}

${rust.text}
${RULE}
JavaScript packages (${javascript.count})
${RULE}

${javascript.text}`;

writeFileSync(OUTPUT, output);
console.log(`${OUTPUT}: Rust ${rust.count}, JavaScript ${javascript.count}`);

#!/usr/bin/env bash
# Windows 版の実行ファイルを、WSL でクロスビルドして作る（cargo-xwin。Windows の側には何も入れない）。
# 中身は Linux 版と同じソース（コミットしていない変更も含む）。インストーラーは GitHub Actions で作る（.github/workflows/windows.yml）。
#
#   scripts/build-windows.sh
#
# できた実行ファイルは、Windows の側のフォルダ（既定は C:\Users\<名前>\dev\modelab\modelab.exe）に写す
# （WSL のフォルダから起動すると遅いため）。写し先は MODELAB_WINDOWS_DIR に WSL のパスで指定して変えられる。
#
# 前に用意するもの（README の「Windows 版を作る」）:
#   cargo install --locked cargo-xwin
#   ~/.local/bin に clang-cl・lld-link・llvm-rc・llvm-lib・llvm-ar（clang-18 と Rust の rust-lld へのリンク）
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"

cd "$root/app"
pnpm tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --no-bundle

exe="$root/target/x86_64-pc-windows-msvc/release/modelab-app.exe"
# Windows のコマンドは、Windows のフォルダで実行する（WSL のフォルダ（UNC パス）だと cmd.exe が警告を出す）
win_home="$(cd /mnt/c && cmd.exe /c "echo %USERPROFILE%" 2>/dev/null | tr -d '\r')"
dest="${MODELAB_WINDOWS_DIR:-$(wslpath "$win_home")/dev/modelab}"
mkdir -p "$dest"
cp "$exe" "$dest/modelab.exe"
echo
echo "できた: $(wslpath -w "$dest/modelab.exe")"

#!/usr/bin/env bash
# Windows 版の実行ファイルを、WSL でクロスビルドして作る（cargo-xwin。Windows の側には何も入れない）。
# 中身は Linux 版と同じソース（コミットしていない変更も含む）。配るインストーラーは GitHub Actions でも作る（.github/workflows/release.yml）。
#
#   scripts/build-windows.sh              実行ファイルだけ
#   scripts/build-windows.sh --installer  NSIS のインストーラーも（makensis が要る: sudo apt install nsis）
#
# できたものは、Windows の側のフォルダ（既定は C:\Users\<名前>\dev\modelab\）に写す（WSL のフォルダから起動すると遅いため）。
# 実行ファイルは modelab.exe、インストーラーは modelab_<版>_x64-setup.exe。写し先は MODELAB_WINDOWS_DIR に WSL のパスで指定して変えられる。
#
# 前に用意するもの（README の「Windows 版を作る」）:
#   cargo install --locked cargo-xwin
#   ~/.local/bin に clang-cl・lld-link・llvm-rc・llvm-lib・llvm-ar（clang-18 と Rust の rust-lld へのリンク）
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"

installer=false
[ "${1:-}" = "--installer" ] && installer=true

cd "$root/app"
if $installer; then
  pnpm tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
else
  pnpm tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --no-bundle
fi

exe="$root/target/x86_64-pc-windows-msvc/release/modelab-app.exe"
# Windows のコマンドは、Windows のフォルダで実行する（WSL のフォルダ（UNC パス）だと cmd.exe が警告を出す）
win_home="$(cd /mnt/c && cmd.exe /c "echo %USERPROFILE%" 2>/dev/null | tr -d '\r')"
dest="${MODELAB_WINDOWS_DIR:-$(wslpath "$win_home")/dev/modelab}"
mkdir -p "$dest"
cp "$exe" "$dest/modelab.exe"
# 「授業のサンプルを開く」は、実行ファイルの隣の samples から写す
mkdir -p "$dest/samples"
cp "$root"/samples/* "$dest/samples/"
echo
echo "できた: $(wslpath -w "$dest/modelab.exe")"
if $installer; then
  for setup in "$root"/target/x86_64-pc-windows-msvc/release/bundle/nsis/*-setup.exe; do
    cp "$setup" "$dest/"
    echo "できた: $(wslpath -w "$dest/$(basename "$setup")")"
  done
fi

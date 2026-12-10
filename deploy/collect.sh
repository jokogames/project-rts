#!/usr/bin/env bash
# Gathers one system's build into the release's file names, the same in every Joko Games project
# (jokogames-com/app/shared/joko.js reads them):
#   <app>-<os>-<arch>-setup.exe | <app>-linux-<arch>.AppImage | <app>-macos-<arch>-setup.pkg   installer
#   <app>-<os>-<arch>.exe | <app>-<os>-<arch>.tar.gz                                          plain build
#   <server>-<os>-<arch>[.exe]                                                                 server
# plus Velopack's feed and packages, as they are (the installed game reads them to update).
#
#   deploy/collect.sh <windows|linux|macos> <x64|arm64> <velopack output dir> <dist dir>
# Needs APP and SERVER in the environment; the builds are in target/release.
set -euo pipefail
os=$1 arch=$2 velopack=$3 dist=$4
: "${APP:?}" "${SERVER:?}"
mkdir -p "$dist"
one() { # the only file matching a pattern in the Velopack output
    local found=("$velopack"/$1)
    [[ ${#found[@]} -eq 1 && -f "${found[0]}" ]] || { echo "::error::expected one $1 in $velopack" >&2; exit 1; }
    printf '%s' "${found[0]}"
}
case "$os" in
    windows)
        cp "target/release/$APP.exe" "$dist/$APP-windows-$arch.exe"
        cp "target/release/$SERVER.exe" "$dist/$SERVER-windows-$arch.exe"
        mv "$(one '*-Setup.exe')" "$dist/$APP-windows-$arch-setup.exe"
        ;;
    linux|macos)
        tar -czf "$dist/$APP-$os-$arch.tar.gz" -C target/release "$APP"
        cp "target/release/$SERVER" "$dist/$SERVER-$os-$arch"
        if [[ $os == linux ]]; then
            mv "$(one '*.AppImage')" "$dist/$APP-linux-$arch.AppImage"
        else
            mv "$(one '*.pkg')" "$dist/$APP-macos-$arch-setup.pkg"
        fi
        ;;
    *) echo "unknown system $os" >&2; exit 1 ;;
esac
# Velopack's own portable zip duplicates the plain build; everything else is its update feed.
rm -f "$velopack"/*-Portable.zip
cp "$velopack"/* "$dist/"
ls -l "$dist"

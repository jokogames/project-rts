#!/usr/bin/env bash
# Puts Red Skirmish online at https://<host>/rts/: the landing page (its downloads come from the
# GitHub release, through /shared/joko.js of the site), the browser game at /rts/play/ and the
# match server behind /rts/play/ws. The old /project-rts/ address redirects there. Run by the CI on a version tag; works by hand from Git Bash too.
#
#   deploy/deploy.sh --host <host> --version <x.y.z> [--build]
#                    [--user <user>]          default root
#                    [--key <private key>]    default ~/.ssh/id_ed25519
#                    [--stage-only]           build the archive into target/deploy, upload nothing
#
# Without --build it takes what is already built: the Linux server in
# target/x86_64-unknown-linux-musl/release/red-server and the browser module in
# target/wasm32-unknown-unknown/web/red-skirmish.wasm. --build needs the rustup targets
# wasm32-unknown-unknown and x86_64-unknown-linux-musl. Either way it needs wasm-bindgen-cli at
# the exact version in Cargo.lock. The server side is deploy/remote.sh.
set -euo pipefail
cd "$(dirname "$0")/.."

host=
user=root
key="$HOME/.ssh/id_ed25519"
version=
build=false
stage_only=false
while (($#)); do
    case "$1" in
        --host) shift; host="$1" ;;
        --user) shift; user="$1" ;;
        --key) shift; key="$1" ;;
        --version) shift; version="$1" ;;
        --build) build=true ;;
        --stage-only) stage_only=true ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done

say() { printf '\033[36m==> %s\033[0m\n' "$*"; }
die() { echo "error: $*" >&2; exit 1; }

[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+ ]] || die "--version must look like 1.2.3"
if ! $stage_only; then
    [[ -n "$host" ]] || die "--host is required"
    [[ -f "$key" ]] || die "no SSH key at $key (--key)"
fi

bindgen_version=$(grep -A1 '^name = "wasm-bindgen"$' Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
[[ "$(wasm-bindgen --version 2>/dev/null | awk '{print $NF}')" == "$bindgen_version" ]] \
    || die "need wasm-bindgen $bindgen_version: cargo install wasm-bindgen-cli --version $bindgen_version --locked"

server_bin=target/x86_64-unknown-linux-musl/release/red-server
wasm=target/wasm32-unknown-unknown/web/red-skirmish.wasm
if $build; then
    say "building the match server for Linux (static musl)"
    cargo build --locked --release --no-default-features --features server --bin red-server --target x86_64-unknown-linux-musl
    say "building the game for the browser"
    cargo build --locked --profile web --target wasm32-unknown-unknown --bin red-skirmish
fi
[[ -f "$server_bin" ]] || die "no match server at $server_bin (build it, or pass --build)"
[[ -f "$wasm" ]] || die "no browser module at $wasm (build it, or pass --build)"

stage=target/deploy
archive=target/red-skirmish-deploy.tar.gz
say "staging"
rm -rf "$stage"
mkdir -p "$stage/site/play"
cp deploy/remote.sh "$stage/"
cp "$server_bin" "$stage/red-server"
sed -e "s|__VERSION__|$version|g" \
    -e "s|__DATE__|$(date -u +%Y-%m-%d)|g" \
    deploy/site/index.html > "$stage/site/index.html"
cp web/index.html web/favicon.svg "$stage/site/play/"
wasm-bindgen --target web --no-typescript --out-dir "$stage/site/play" --out-name red-skirmish "$wasm"
if command -v wasm-opt >/dev/null; then
    say "shrinking the module"
    wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
        "$stage/site/play/red-skirmish_bg.wasm" -o "$stage/site/play/red-skirmish_bg.wasm"
fi
du -h "$stage/site/play/red-skirmish_bg.wasm"
tar -czf "$archive" -C "$stage" .
if $stage_only; then
    say "staged, nothing uploaded: $stage"
    exit 0
fi

ssh_opts=(-i "$key" -o BatchMode=yes -o ConnectTimeout=20)
remote="$user@$host"
say "uploading to $host"
scp "${ssh_opts[@]}" "$archive" "$remote:/tmp/red-skirmish-deploy.tar.gz"
# remote.sh writes systemd units and Apache configuration, so it runs as root.
sudo=
[[ "$user" == root ]] || sudo=sudo
ssh "${ssh_opts[@]}" "$remote" "set -e
rm -rf /tmp/red-skirmish-deploy && mkdir -p /tmp/red-skirmish-deploy
tar -xzf /tmp/red-skirmish-deploy.tar.gz -C /tmp/red-skirmish-deploy
cd /tmp/red-skirmish-deploy && $sudo sh remote.sh
rm -rf /tmp/red-skirmish-deploy /tmp/red-skirmish-deploy.tar.gz"

url="https://$host/rts/"
say "checking $url"
page=$(curl -s -o /dev/null -w '%{http_code}' "$url")
play=$(curl -s -o /dev/null -w '%{http_code}' "${url}play/")
wasm_type=$(curl -sI "${url}play/red-skirmish_bg.wasm" | tr -d '\r' | awk -F': ' 'tolower($1)=="content-type"{print $2}')
# A plain GET on the WebSocket path: 404 means Apache isn't forwarding it.
ws=$(curl -s -o /dev/null -w '%{http_code}' "${url}play/ws")
echo "    page $page, game $play, module ${wasm_type:-?}, websocket $ws"
[[ "$page" == 200 ]] || die "the landing page did not answer 200"
[[ "$play" == 200 ]] || die "the game page did not answer 200"
curl -s "$url" | grep -q "$version" || die "the landing page does not show version $version"
[[ "$ws" != 404 ]] || die "/rts/play/ws is not forwarded to the match server"
old=$(curl -s -o /dev/null -w '%{http_code} %{redirect_url}' "https://$host/project-rts/play/")
old_ws=$(curl -s -o /dev/null -w '%{http_code}' "https://$host/project-rts/play/ws")
echo "    old address: $old, old websocket $old_ws"
[[ "$old" == "301 https://$host/rts/play/" ]] || die "/project-rts/play/ does not redirect to /rts/play/"
[[ "$old_ws" != 404 && "$old_ws" != 301 ]] || die "/project-rts/play/ws no longer reaches the match server"
printf '\033[32mRed Skirmish %s is live at %s\033[0m\n' "$version" "$url"

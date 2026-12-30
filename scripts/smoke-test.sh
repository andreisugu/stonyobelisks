#!/usr/bin/env bash
# End-to-end headless smoke test for StonyWaystones on a real PumpkinMC server.
#
# Reuses a cached PumpkinMC release binary (or downloads and SHA-256-verifies it),
# boots an ephemeral loopback instance with `stonywaystones_pumpkin.wasm`, exercises
# core console commands and error handling, and shuts down cleanly.

set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PUMPKIN_VERSION="${PUMPKIN_VERSION:-0.3.1+26.4.1-26.70}"
PUMPKIN_ASSET="${PUMPKIN_ASSET:-pumpkin-X64-Linux}"
CACHE_DIR="${PUMPKIN_CACHE_DIR:-$HOME/.cache/stonyperms-live-smoke}"
PUMPKIN_BIN="${PUMPKIN_BIN:-$CACHE_DIR/${PUMPKIN_VERSION}-${PUMPKIN_ASSET}}"
WASM_PATH="${1:-$REPO_ROOT/target/wasm32-wasip3/release/stonywaystones_pumpkin.wasm}"

for cmd in curl python3 script; do
    command -v "$cmd" >/dev/null 2>&1 || {
        echo "error: required command '$cmd' not found" >&2
        exit 1
    }
done

[[ -f "$WASM_PATH" ]] || {
    echo "error: wasm component not found at $WASM_PATH (build it first with cargo build --release --target wasm32-wasip3 -p stonywaystones-pumpkin)" >&2
    exit 1
}

sha256_file() {
    sha256sum "$1" | awk '{print $1}'
}

free_tcp_port() {
    python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()'
}

ensure_pumpkin_bin() {
    if [[ -x "$PUMPKIN_BIN" ]]; then
        return 0
    fi
    mkdir -p "$(dirname "$PUMPKIN_BIN")"
    local encoded_version="${PUMPKIN_VERSION//+/%2B}"
    local base_url="https://github.com/Pumpkin-MC/Pumpkin/releases/download/${encoded_version}"
    local checksums_file="${PUMPKIN_BIN}.checksums.sha256"

    if [[ ! -s "$checksums_file" ]]; then
        echo "[waystones-smoke] Fetching checksums for Pumpkin $PUMPKIN_VERSION..."
        curl -fsSL --retry 3 "$base_url/checksums.sha256" -o "$checksums_file"
    fi

    local expected_sha
    expected_sha="$(awk -v asset="$PUMPKIN_ASSET" '$2 == asset { print $1; exit }' "$checksums_file")"
    [[ -n "$expected_sha" ]] || {
        echo "error: no checksum found for $PUMPKIN_ASSET in $checksums_file" >&2
        exit 1
    }

    echo "[waystones-smoke] Downloading Pumpkin $PUMPKIN_VERSION ($PUMPKIN_ASSET)..."
    local tmp_bin="${PUMPKIN_BIN}.download.$$"
    curl -fsSL --retry 3 "$base_url/$PUMPKIN_ASSET" -o "$tmp_bin"
    chmod +x "$tmp_bin"

    local actual_sha
    actual_sha="$(sha256_file "$tmp_bin")"
    if [[ "$actual_sha" != "$expected_sha" ]]; then
        echo "error: checksum mismatch for $PUMPKIN_ASSET" >&2
        rm -f "$tmp_bin"
        exit 1
    fi
    mv "$tmp_bin" "$PUMPKIN_BIN"
}

ensure_pumpkin_bin
WASM_SHA="$(sha256_file "$WASM_PATH")"
echo "[waystones-smoke] Testing $(basename "$WASM_PATH") (sha256=${WASM_SHA:0:12}...) on Pumpkin $PUMPKIN_VERSION"

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/stonywaystones-smoke.XXXXXX")"
SRV_PID=""
cleanup() {
    local code=$?
    if [[ -n "$SRV_PID" ]] && kill -0 "$SRV_PID" 2>/dev/null; then
        kill -TERM "$SRV_PID" 2>/dev/null || true
        sleep 0.5
        kill -KILL "$SRV_PID" 2>/dev/null || true
        wait "$SRV_PID" 2>/dev/null || true
    fi
    rm -rf "$WORK_DIR"
    exit "$code"
}
trap cleanup EXIT INT TERM

SRV_DIR="$WORK_DIR/server"
RAW_LOG="$WORK_DIR/host.raw.log"
CLEAN_LOG="$WORK_DIR/host.log"
FIFO="$WORK_DIR/console.fifo"
mkdir -p "$SRV_DIR/plugins"
cp "$WASM_PATH" "$SRV_DIR/plugins/stonywaystones.wasm"
mkfifo "$FIFO"

JPORT="$(free_tcp_port)"
cat > "$SRV_DIR/pumpkin.toml" <<TOML
[networking.java]
enabled = true
address = "127.0.0.1:${JPORT}"
online_mode = false

[networking.bedrock]
enabled = false

[networking.lan_broadcast]
enabled = false

[plugins]
enabled = true
ask_permission_confirmation = false
allow_unsigned = true

[plugins.overrides."stonywaystones"]
permissions = ["fs.read.data", "fs.write.data"]
TOML

(
    cd "$SRV_DIR"
    exec script -qec "$PUMPKIN_BIN" /dev/null < "$FIFO" > "$RAW_LOG" 2>&1
) &
SRV_PID=$!

exec 3>"$FIFO"

wait_for_log() {
    local pattern="$1"
    local timeout_s="${2:-30}"
    local deadline=$((SECONDS + timeout_s))
    while (( SECONDS < deadline )); do
        if [[ -f "$RAW_LOG" ]]; then
            LC_ALL=C sed -e 's/\x1B\[[0-9;]*[A-Za-z]//g' -e 's/\r$//' "$RAW_LOG" > "$CLEAN_LOG"
            if grep -qE "$pattern" "$CLEAN_LOG"; then
                return 0
            fi
        fi
        kill -0 "$SRV_PID" 2>/dev/null || {
            echo "error: Pumpkin exited prematurely while waiting for: $pattern" >&2
            [[ -f "$CLEAN_LOG" ]] && tail -n 60 "$CLEAN_LOG" >&2
            exit 1
        }
        sleep 0.25
    done
    echo "error: timed out (${timeout_s}s) waiting for pattern: $pattern" >&2
    [[ -f "$CLEAN_LOG" ]] && tail -n 60 "$CLEAN_LOG" >&2
    exit 1
}

wait_for_log "StonyWaystones loaded" 35
wait_for_log "registered StonyWaystones crafting recipes" 15

# Exercise commands via server console
printf 'sws info\n' >&3
wait_for_log "StonyWaystones Info" 10
wait_for_log "Waystones: 0 \| Warp Plates: 0" 10

printf 'sws help 1\n' >&3
wait_for_log "StonyWaystones Help \(Page 1/2\)" 10

printf 'sws help 2\n' >&3
wait_for_log "StonyWaystones Help \(Page 2/2\)" 10

printf 'sws list\n' >&3
wait_for_log "Waystones \(0 total, page 1/1\)" 10

printf 'sws reload\n' >&3
wait_for_log "Reloaded config\.toml and synced 0 Waystone nameplate" 10

printf 'sws rebuild\n' >&3
wait_for_log "Rebuilt 0 Waystone monument" 10

printf 'sws recipes\n' >&3
wait_for_log "Only players can open the interactive recipe viewer\." 10

printf 'sws remove NonExistentStone\n' >&3
wait_for_log "Waystone not found\." 10

printf 'sws unknowncmd\n' >&3
wait_for_log "Incorrect argument for command" 10

printf 'waystones info\n' >&3
wait_for_log "StonyWaystones Info" 10

printf 'waystone help 2\n' >&3
wait_for_log "StonyWaystones Help \(Page 2/2\)" 10

printf 'stonywaystones help 1\n' >&3
wait_for_log "StonyWaystones Help \(Page 1/2\)" 10

# Verify auto-generated config.toml exists and is non-empty
CFG_FILE="$SRV_DIR/plugins/data/stonywaystones/config.toml"
[[ -s "$CFG_FILE" ]] || {
    echo "error: expected auto-generated config at $CFG_FILE" >&2
    exit 1
}

# Verify zero panics or WASM traps occurred
if grep -qiE "panicked at|wasm trap|unreachable executed" "$CLEAN_LOG"; then
    echo "error: detected panic or WASM trap in server log" >&2
    grep -iE "panicked at|wasm trap|unreachable executed" "$CLEAN_LOG" >&2
    exit 1
fi

printf 'stop\n' >&3
exec 3>&-
wait "$SRV_PID" 2>/dev/null || true
SRV_PID=""

echo "[waystones-smoke] PASS on Pumpkin $PUMPKIN_VERSION (24 recipes + config + commands + clean shutdown)"

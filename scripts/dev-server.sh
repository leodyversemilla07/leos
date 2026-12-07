#!/usr/bin/env bash
# Start, stop or restart the Leos API for local development.
#
#   scripts/dev-server.sh start    build and run in the background
#   scripts/dev-server.sh stop     stop it
#   scripts/dev-server.sh restart  stop, rebuild, start
#   scripts/dev-server.sh logs     follow the log
#
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PID_FILE="$ROOT/.leos-server.pid"
LOG_FILE="${LEOS_LOG_FILE:-/tmp/leos-server.log}"
BIN="$ROOT/target/debug/laravel"

export SERVER_HOST="${SERVER_HOST:-127.0.0.1}"
export SERVER_PORT="${SERVER_PORT:-8080}"
export LEOS_DEV_MODE="${LEOS_DEV_MODE:-true}"
export LEOS_PARTNER_KEY="${LEOS_PARTNER_KEY:-dev-partner-key}"

stop() {
    if [[ -f "$PID_FILE" ]] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
        kill "$(cat "$PID_FILE")" 2>/dev/null || true
        sleep 1
        kill -9 "$(cat "$PID_FILE")" 2>/dev/null || true
    fi
    rm -f "$PID_FILE"
}

start() {
    stop
    (
        cd "$ROOT"
        cargo build -p laravel
        "$BIN" migrate --force
        if [[ "${LEOS_SEED:-true}" == "true" ]]; then
            "$BIN" db:seed wallet --force
        fi
        setsid "$BIN" </dev/null >"$LOG_FILE" 2>&1 &
        echo "$!" >"$PID_FILE"
    )
    sleep 3
    if ! kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
        echo "the server failed to start; last lines of $LOG_FILE:" >&2
        tail -20 "$LOG_FILE" >&2
        exit 1
    fi
    echo "Leos listening on http://${SERVER_HOST}:${SERVER_PORT} (pid $(cat "$PID_FILE"))"
}

case "${1:-start}" in
    start) start ;;
    stop) stop; echo "stopped" ;;
    restart) start ;;
    logs) tail -f "$LOG_FILE" ;;
    *) echo "usage: $0 {start|stop|restart|logs}" >&2; exit 1 ;;
esac

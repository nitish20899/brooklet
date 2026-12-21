#!/bin/sh
# Starts Brooklet from its source and opens it in your browser. (The desktop app needs none of this.)
#   ./start.sh            start (or, if it is already running, just open it)
#   NO_OPEN=1 ./start.sh  start without opening the browser
# Stop it with Ctrl+C in the window it runs in.

cd "$(dirname "$0")" || exit 1

# A double-clicked script does not always get your usual PATH, so look in the usual places for Rust.
if ! command -v cargo >/dev/null 2>&1; then
  for dir in "$HOME/.cargo/bin" /opt/homebrew/opt/rustup/bin /opt/homebrew/bin /usr/local/bin; do
    [ -x "$dir/cargo" ] && PATH="$dir:$PATH"
  done
  export PATH
fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "Rust was not found. Install it from https://rustup.rs, then run this again."
  exit 1
fi

# The port comes from PORT, then from .env, then the default.
if [ -z "$PORT" ] && [ -f .env ]; then
  PORT=$(sed -n 's/^[[:space:]]*PORT[[:space:]]*=[[:space:]]*\([0-9][0-9]*\).*/\1/p' .env | tail -n 1)
fi
PORT=${PORT:-4319}
export PORT
URL="http://localhost:$PORT"

show() {
  [ -n "$NO_OPEN" ] && return 0
  if command -v open >/dev/null 2>&1; then open "$URL"
  elif command -v xdg-open >/dev/null 2>&1; then xdg-open "$URL" >/dev/null 2>&1
  fi
}

if curl -s -o /dev/null --max-time 2 "$URL/api/data" 2>/dev/null; then
  echo "Brooklet is already running at $URL"
  show
  exit 0
fi

# Build first, so the wait for the browser below starts when the program does. The first build takes a
# few minutes; after that it is a second or two.
echo "Building Brooklet…"
cargo build --release -p brooklet || exit 1

# Open the browser once the server answers.
(
  tries=0
  while [ "$tries" -lt 40 ]; do
    if curl -s -o /dev/null --max-time 1 "$URL/api/data" 2>/dev/null; then show; exit 0; fi
    tries=$((tries + 1))
    sleep 0.25
  done
) &

echo "Starting Brooklet at $URL  (Ctrl+C stops it)"
exec target/release/brooklet

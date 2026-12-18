#!/usr/bin/env bash
# Build Battery Monitor. Run ./build.sh --help for options.
set -euo pipefail

cd "$(dirname "$0")"

NAME=battery-monitor
WIN_TARGET=x86_64-pc-windows-gnu
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"
DESKTOP_FILE="$HOME/.local/share/applications/$NAME.desktop"
ICON_FILE="$HOME/.local/share/icons/hicolor/256x256/apps/$NAME.png"

usage() {
    cat <<EOF
Usage: ./build.sh [options]

With no options, builds the Linux release binary (target/release/$NAME).

Options:
  -c, --check     run cargo fmt --check, clippy and tests first
  -i, --install   install to $INSTALL_DIR and add a menu entry
  -r, --restart   stop the running instance and start the new build
  -w, --windows   also cross-build the Windows .exe (needs mingw-w64)
  -h, --help      show this help
EOF
}

check=false install=false restart=false windows=false
for arg in "$@"; do
    case "$arg" in
        -c|--check)   check=true ;;
        -i|--install) install=true ;;
        -r|--restart) restart=true ;;
        -w|--windows) windows=true ;;
        -h|--help)    usage; exit 0 ;;
        *) echo "unknown option: $arg" >&2; usage >&2; exit 2 ;;
    esac
done

step() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }

command -v cargo >/dev/null || { echo "cargo not found: install Rust from https://rustup.rs" >&2; exit 1; }

if $check; then
    step "Checking"
    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test --quiet
fi

step "Building Linux release"
cargo build --release
bin="target/release/$NAME"
echo "$bin ($(du -h "$bin" | cut -f1))"

if $windows; then
    step "Building Windows release"
    if ! command -v x86_64-w64-mingw32-gcc >/dev/null; then
        echo "mingw-w64 not found: sudo apt install mingw-w64" >&2
        exit 1
    fi
    rustup target list --installed | grep -qx "$WIN_TARGET" || rustup target add "$WIN_TARGET"
    cargo build --release --target "$WIN_TARGET"
    exe="target/$WIN_TARGET/release/$NAME.exe"
    echo "$exe ($(du -h "$exe" | cut -f1))"
fi

if $install; then
    step "Installing to $INSTALL_DIR"
    mkdir -p "$INSTALL_DIR" "$(dirname "$DESKTOP_FILE")" "$(dirname "$ICON_FILE")"
    # Copy then rename, so a running instance keeps its (old) binary intact.
    cp "$bin" "$INSTALL_DIR/.$NAME.new"
    mv -f "$INSTALL_DIR/.$NAME.new" "$INSTALL_DIR/$NAME"
    cp assets/icon.png "$ICON_FILE"
    cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Name=Battery Monitor
Comment=Battery overlay for game controllers
Exec=$INSTALL_DIR/$NAME
Icon=$NAME
Categories=Utility;Game;
Terminal=false
EOF
    echo "$INSTALL_DIR/$NAME"
    bin="$INSTALL_DIR/$NAME"
fi

if $restart; then
    step "Restarting"
    if pkill -x "$NAME"; then
        # Wait for it to exit (it saves settings on the way out).
        for _ in $(seq 20); do pgrep -x "$NAME" >/dev/null || break; sleep 0.1; done
    fi
    nohup "$bin" >/dev/null 2>&1 &
    disown
    echo "started $bin (pid $!)"
fi

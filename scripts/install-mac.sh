#!/bin/bash
# Installs the latest Clipekho. A download made this way gets no Gatekeeper warning,
# which also means Apple has not checked the app.
set -euo pipefail

# Everything is in a function, so a half downloaded script runs nothing
main() {
  local url=${CLIPEKHO_URL:-https://github.com/enizvk/clipekho/releases/latest/download/Clipekho_universal.app.tar.gz}
  local dir=${CLIPEKHO_DIR:-/Applications}
  local app="$dir/Clipekho.app"
  [ "$(uname)" = Darwin ] || { echo "This installer is for macOS" >&2; exit 1; }
  if pgrep -f "$app/Contents/MacOS/" > /dev/null; then
    echo "Quit Clipekho first, then run this again" >&2
    exit 1
  fi
  work=$(mktemp -d)
  trap 'rm -r "$work"' EXIT
  echo "Downloading Clipekho..."
  curl -fsSL "$url" -o "$work/app.tar.gz"
  tar -xzf "$work/app.tar.gz" -C "$work"
  codesign --verify --deep --strict "$work/Clipekho.app"
  mkdir -p "$dir"
  # The old app goes away with the temporary folder. Your clips are not inside it.
  if [ -e "$app" ]; then mv "$app" "$work/old.app"; fi
  mv "$work/Clipekho.app" "$app"
  echo "Installed in $app"
}
main "$@"

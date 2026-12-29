#!/bin/bash
# Signs the finished Mac files with our own certificate, so macOS sees every version as the same app.
# Usage: MAC_SIGN_P12=... MAC_SIGN_PASSWORD=... scripts/sign-mac.sh <folder with the .app.tar.gz and .dmg>
set -euo pipefail
out=$(cd "$1" && pwd)
if [ -z "${MAC_SIGN_P12:-}" ]; then
  echo "No certificate, the app keeps its ad-hoc signature"
  exit 0
fi
work=$(mktemp -d)
keychain="$work/sign.keychain-db"
keychains=()
while IFS= read -r k; do keychains+=("$k"); done < <(security list-keychains -d user | sed 's/^ *"//; s/"$//')
cleanup() {
  security list-keychains -d user -s "${keychains[@]}"
  security delete-keychain "$keychain" 2>/dev/null || true
  rm -r "$work"
}
trap cleanup EXIT

# A throwaway keychain, so the key never lands in a real one
lock=$(/usr/bin/openssl rand -hex 24)
security create-keychain -p "$lock" "$keychain"
security unlock-keychain -p "$lock" "$keychain"
printf %s "$MAC_SIGN_P12" | base64 -d > "$work/cert.p12"
security import "$work/cert.p12" -k "$keychain" -P "$MAC_SIGN_PASSWORD" -T /usr/bin/codesign > /dev/null
security set-key-partition-list -S apple-tool:,apple: -s -k "$lock" "$keychain" > /dev/null
security list-keychains -d user -s "$keychain" "${keychains[@]}"
id=$(security find-identity -p codesigning "$keychain" | grep -oE '[0-9A-F]{40}' | head -1)

tar="$out/Clipekho_universal.app.tar.gz"
mkdir "$work/app"
tar -xzf "$tar" -C "$work/app"
app="$work/app/Clipekho.app"
codesign --force --sign "$id" --keychain "$keychain" --preserve-metadata=identifier,entitlements,flags "$app"
codesign --verify --deep --strict "$app"
COPYFILE_DISABLE=1 tar -czf "$tar" -C "$work/app" Clipekho.app

dmg=$(ls "$out"/*.dmg)
ln -s /Applications "$work/app/Applications"
hdiutil create -quiet -ov -volname Clipekho -fs HFS+ -format UDZO -srcfolder "$work/app" "$dmg"
echo "Signed $app"

#!/bin/bash
# Checks the Mac signing and install scripts on throwaway apps and a throwaway certificate
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d)
trap 'rm -r "$t"' EXIT
fail() { echo "FAIL: $1"; exit 1; }

# A tiny app and a dmg, like the ones a release build leaves behind
release() { # folder, program
  mkdir -p "$1/src/Clipekho.app/Contents/MacOS"
  cp "$2" "$1/src/Clipekho.app/Contents/MacOS/clipekho"
  cat > "$1/src/Clipekho.app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.clipekho.desktop</string>
<key>CFBundleExecutable</key><string>clipekho</string>
</dict></plist>
PLIST
  codesign --force --sign - "$1/src/Clipekho.app" 2>/dev/null
  tar -czf "$1/Clipekho_universal.app.tar.gz" -C "$1/src" Clipekho.app
  echo old > "$1/Clipekho.dmg"
}
# What macOS remembers an app by
identity() { # folder
  mkdir -p "$1/open"
  tar -xzf "$1/Clipekho_universal.app.tar.gz" -C "$1/open"
  codesign -d -r- "$1/open/Clipekho.app" 2>&1 | grep 'designated'
}

keychains=$(security list-keychains -d user)
release "$t/one" /usr/bin/true
release "$t/two" /bin/echo
cp "$t/one/Clipekho_universal.app.tar.gz" "$t/untouched.tar.gz"
MAC_SIGN_P12= bash "$here/sign-mac.sh" "$t/one" > /dev/null
cmp -s "$t/untouched.tar.gz" "$t/one/Clipekho_universal.app.tar.gz" || fail "no certificate must change nothing"

! bash "$here/signing-cert.sh" "$here/../signing-test" > /dev/null 2>&1 || fail "the key must stay out of the repository"
[ ! -e "$here/../signing-test" ] || fail "nothing may be written in the repository"
bash "$here/signing-cert.sh" "$t/cert" > /dev/null
! bash "$here/signing-cert.sh" "$t/cert" > /dev/null 2>&1 || fail "a certificate must never be overwritten"
export MAC_SIGN_P12="$(cat "$t/cert/MAC_SIGN_P12.txt")"
export MAC_SIGN_PASSWORD="$(cat "$t/cert/MAC_SIGN_PASSWORD.txt")"
for v in one two; do bash "$here/sign-mac.sh" "$t/$v" > /dev/null; done
first=$(identity "$t/one")
[[ $first == *'certificate leaf'* ]] || fail "not signed with the certificate: $first"
[[ $first == "$(identity "$t/two")" ]] || fail "two versions must look like the same app"
hdiutil verify "$t/one/Clipekho.dmg" > /dev/null 2>&1 || fail "the dmg was not rebuilt"
[[ $keychains == "$(security list-keychains -d user)" ]] || fail "the keychain list was not restored"
echo "signing ok"

export CLIPEKHO_DIR="$t/Applications"
mkdir -p "$CLIPEKHO_DIR/Clipekho.app/old"
CLIPEKHO_URL="file://$t/one/Clipekho_universal.app.tar.gz" bash "$here/install-mac.sh" > /dev/null
codesign --verify --strict "$CLIPEKHO_DIR/Clipekho.app" || fail "not installed"
[ ! -e "$CLIPEKHO_DIR/Clipekho.app/old" ] || fail "the old app was not replaced"
echo broken > "$t/broken.tar.gz"
! CLIPEKHO_URL="file://$t/broken.tar.gz" bash "$here/install-mac.sh" > /dev/null 2>&1 || fail "a broken download must fail"
codesign --verify --strict "$CLIPEKHO_DIR/Clipekho.app" || fail "a broken download must keep the app"
echo "install ok"

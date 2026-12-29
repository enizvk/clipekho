#!/bin/bash
# Makes our own free signing certificate. Run it once, then keep the folder somewhere safe:
# a new certificate makes macOS ask every user for Accessibility access again.
# Usage: scripts/signing-cert.sh <folder outside the repository>
set -euo pipefail
out=${1:?usage: signing-cert.sh <folder>}
if [ -e "$out/MAC_SIGN_P12.txt" ]; then echo "$out already holds a certificate" >&2; exit 1; fi
umask 077
# This repository is public, so the key must never be inside it
repo=$(cd "$(dirname "$0")/.." && pwd -P)
made=""
[ -d "$out" ] || made=yes
mkdir -p "$out"
if [[ "$(cd "$out" && pwd -P)/" == "$repo"/* ]]; then
  [ -z "$made" ] || rmdir "$out"
  echo "Choose a folder outside the repository" >&2
  exit 1
fi
work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
cat > "$work/cert.cfg" <<CFG
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = Clipekho Self-Signed
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
CFG
# The system openssl makes a file that the keychain can read
ssl=/usr/bin/openssl
$ssl req -x509 -newkey rsa:2048 -nodes -days 7300 -config "$work/cert.cfg" -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
P12_PASSWORD=$($ssl rand -hex 24)
export P12_PASSWORD
$ssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" -out "$work/cert.p12" -passout env:P12_PASSWORD
base64 -i "$work/cert.p12" > "$out/MAC_SIGN_P12.txt"
printf %s "$P12_PASSWORD" > "$out/MAC_SIGN_PASSWORD.txt"
echo "Add the two files in $out as GitHub secrets with the same names."

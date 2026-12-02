#!/bin/sh
# Makes the self-signed code signing identity of Pandore releases
# (docs/DECISIONS.md, "macOS signing"). Run once, keep OUT_DIR private.
#
#   shells/macos/scripts/make-signing-cert.sh OUT_DIR
#
# Writes OUT_DIR/pandore-sign.p12, its password in OUT_DIR/password.txt and
# the base64 of the p12 in OUT_DIR/pandore-sign.p12.b64 (for the GitHub secret
# MACOS_SIGN_P12; the password goes in MACOS_SIGN_P12_PASSWORD).
# A new certificate is a new identity: macOS asks the permissions again.
set -eu

out="${1:?usage: $0 OUT_DIR}"
mkdir -p "$out"
umask 077
[ ! -e "$out/pandore-sign.p12" ] || { echo "$out/pandore-sign.p12 exists: keep it, a new one resets the permissions" >&2; exit 1; }

openssl req -x509 -newkey rsa:3072 -sha256 -days 7300 -noenc \
    -keyout "$out/key.pem" -out "$out/cert.pem" -subj "/CN=Pandore Self-Signed" \
    -addext "basicConstraints=critical,CA:false" \
    -addext "keyUsage=critical,digitalSignature" \
    -addext "extendedKeyUsage=critical,codeSigning"
openssl rand -hex 16 > "$out/password.txt"
# 3DES and SHA-1: the only PKCS#12 algorithms `security import` reads.
openssl pkcs12 -export -inkey "$out/key.pem" -in "$out/cert.pem" -name "Pandore Self-Signed" \
    -certpbe PBE-SHA1-3DES -keypbe PBE-SHA1-3DES -macalg sha1 \
    -passout "file:$out/password.txt" -out "$out/pandore-sign.p12"
base64 -i "$out/pandore-sign.p12" > "$out/pandore-sign.p12.b64"
rm "$out/key.pem"
echo "identity in $out/pandore-sign.p12 (certificate $out/cert.pem)"

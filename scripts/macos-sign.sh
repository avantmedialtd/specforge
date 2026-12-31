#!/usr/bin/env bash
# Sign, notarize and package the macOS artifacts of a release.
#
#   scripts/macos-sign.sh <unsigned-dir> <x.y.z> <out-dir>
#   scripts/macos-sign.sh --ad-hoc <unsigned-dir> <x.y.z> <out-dir>
#   scripts/macos-sign.sh --check-secrets
#
# <unsigned-dir> is what build-macos.yml hands over; its files are signed in
# place:
#
#   SpecForge.app
#   universal/specforge-tui, universal/specforge-serve
#   darwin-x64/specforge-serve, darwin-arm64/specforge-serve
#
# <out-dir> receives bundles/ (the release assets) and npm-binaries/.
#
# --ad-hoc is the local dry run. It signs with no certificate and skips the
# keychain, Apple's timestamp and notary services, and Gatekeeper.
# --check-secrets only checks that every credential below is set.
#
# This holds the signing key, so it runs nothing but macOS's own tools and jq.
set -euo pipefail

TEAM_ID=9GZEWFDWZ3
SECRETS="APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_API_KEY_P8 APPLE_API_KEY_ID APPLE_API_ISSUER"
NOTARY_TIMEOUT=5400 # seconds per submission; a team's first ones can be slow
HDIUTIL_TIMEOUT=300 # seconds; hdiutil sometimes hangs instead of failing

fail() { echo "::error::$*" >&2; exit 1; }
step() { echo "==> $*"; }

check_secrets() {
  local name missing=0
  for name in $SECRETS; do
    if [ -z "${!name:-}" ]; then
      echo "::error::$name is not set in the release-signing environment" >&2
      missing=1
    fi
  done
  return "$missing"
}

adhoc=false
case "${1:-}" in
  --check-secrets) check_secrets; echo "Every signing secret is set."; exit 0 ;;
  --ad-hoc) adhoc=true; shift ;;
esac
[ $# -eq 3 ] || fail "usage: macos-sign.sh [--ad-hoc] <unsigned-dir> <x.y.z> <out-dir>"
unsigned="$1" version="$2" out="$3"
$adhoc || check_secrets

work="$(mktemp -d)"
keychain="$work/signing.keychain-db"
cleanup() {
  if [ -f "$keychain" ]; then security delete-keychain "$keychain" || true; fi
  rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# Without this, tar stores extended attributes as extra `._` files.
export COPYFILE_DISABLE=1

# --- signing ----------------------------------------------------------------

import_certificate() {
  local password p12="$work/certificate.p12" existing=() entry
  password="$(openssl rand -hex 24)"
  (umask 077 && printf %s "$APPLE_CERTIFICATE" | base64 --decode >"$p12") ||
    fail "APPLE_CERTIFICATE is not valid base64"

  security create-keychain -p "$password" "$keychain"
  security set-keychain-settings -t 21600 -u "$keychain"
  security unlock-keychain -p "$password" "$keychain"
  security import "$p12" -f pkcs12 -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" \
    -T /usr/bin/codesign
  rm "$p12"
  # Lets codesign use the key without a dialog nobody can answer.
  security set-key-partition-list -S apple-tool:,apple:,codesign: -s \
    -k "$password" "$keychain" >/dev/null

  # Deleting the keychain also removes it from this list.
  while IFS= read -r entry; do existing+=("$entry"); done \
    < <(security list-keychains -d user | sed -E 's/^ *"(.*)"$/\1/')
  security list-keychains -d user -s "$keychain" ${existing[@]+"${existing[@]}"}
}

# Print the hash of the one identity to sign with.
find_identity() {
  local found count
  # `|| true`: no match must reach the message below, not end the script here.
  found="$(security find-identity -v -p codesigning "$keychain" |
    grep -E "\"Developer ID Application: .*\($TEAM_ID\)\"" | awk '{print $2}' || true)"
  count="$(grep -c . <<<"$found" || true)"
  if [ "$count" != 1 ]; then
    echo "Every identity in the certificate, including invalid ones:" >&2
    security find-identity -p codesigning "$keychain" >&2 || true
    fail "Expected one valid 'Developer ID Application' identity for team $TEAM_ID, found $count"
  fi
  echo "$found"
}

sign() { codesign --force --sign "$identity" "${sign_options[@]}" "$@"; }
sign_code() { sign --options runtime "$@"; }

# verify_code <path> <main executable> <identifier> <architecture>...
# Checks every slice: `codesign --display` alone reports only the host's.
verify_code() {
  local target="$1" binary="$2" identifier="$3" arch info
  shift 3
  [ "$(lipo -archs "$binary" | tr ' ' '\n' | sort)" = "$(printf '%s\n' "$@" | sort)" ] ||
    fail "$binary contains $(lipo -archs "$binary"), expected $*"
  codesign --verify --deep --strict --all-architectures --verbose=2 "$target"
  for arch in "$@"; do
    info="$(codesign --display --verbose=4 --architecture "$arch" "$target" 2>&1)"
    grep -qx "Identifier=$identifier" <<<"$info" || fail "$target ($arch): wrong identifier"
    grep -qE 'flags=.*[(,]runtime[,)]' <<<"$info" || fail "$target ($arch): no hardened runtime"
    $adhoc || verify_developer_id "$target ($arch)" "$info"
  done
}

verify_developer_id() {
  grep -q '^Authority=Developer ID Application: ' <<<"$2" || fail "$1: not a Developer ID signature"
  grep -qx "TeamIdentifier=$TEAM_ID" <<<"$2" || fail "$1: wrong team"
  grep -q '^Timestamp=' <<<"$2" || fail "$1: no secure timestamp"
}

# --- notarization -----------------------------------------------------------

notary() { xcrun notarytool "$@" "${notary_auth[@]}"; }

# Submit without waiting, so the log has the id even if the wait never ends.
submit() {
  local id
  id="$(notary submit "$1" --output-format json | jq -er .id)" || fail "Could not submit $1"
  echo "$(basename "$1") submitted to Apple as $id" >&2
  echo "$id"
}

await_notarization() {
  local name="$1" id="$2" deadline=$((SECONDS + NOTARY_TIMEOUT)) status
  while :; do
    # A failed query is not a verdict: ask again until the deadline.
    status="$(notary info "$id" --output-format json | jq -r .status)" || status=unknown
    case "$status" in
      Accepted) echo "$name: accepted"; return ;;
      "In Progress" | unknown | null | "") ;;
      *)
        notary log "$id" || true
        fail "Apple did not notarize $name ($id): $status"
        ;;
    esac
    [ "$SECONDS" -lt "$deadline" ] || fail "$name ($id) is still '$status' after ${NOTARY_TIMEOUT}s"
    sleep 30
  done
}

# A ticket can take a moment to appear after the submission is accepted.
staple() {
  local try
  for try in 1 2 3 4 5; do
    if xcrun stapler staple "$1"; then break; fi
    echo "Staple attempt $try failed" >&2
    sleep 30
  done
  xcrun stapler validate "$1" || fail "$1 has no valid ticket stapled"
}

# Ask Gatekeeper. The source is checked too, because a Mac with assessments
# turned off accepts everything.
assess() {
  local target="$1" info
  shift
  info="$(spctl --assess --verbose=4 "$@" "$target" 2>&1)" || fail "Gatekeeper rejects $target: $info"
  echo "$info"
  grep -qx 'source=Notarized Developer ID' <<<"$info" || fail "$target is not assessed as notarized"
}

# --- disk image -------------------------------------------------------------

create_dmg() {
  local try
  for try in 1 2 3 4 5; do
    # macOS has no `timeout`; the alarm survives exec and ends a hung hdiutil.
    if perl -e 'alarm shift; exec @ARGV' "$HDIUTIL_TIMEOUT" \
      hdiutil create -volname SpecForge -srcfolder "$1" -fs HFS+ -format UDZO -ov "$2"; then
      return
    fi
    echo "hdiutil attempt $try failed" >&2
    sleep 10
  done
  fail "hdiutil could not create $2"
}

# ----------------------------------------------------------------------------

app="$unsigned/SpecForge.app"
tui="$unsigned/universal/specforge-tui"
serve="$unsigned/universal/specforge-serve"
serve_x64="$unsigned/darwin-x64/specforge-serve"
serve_arm64="$unsigned/darwin-arm64/specforge-serve"
for path in "$app" "$tui" "$serve" "$serve_x64" "$serve_arm64"; do
  [ -e "$path" ] || fail "Missing $path"
done

if $adhoc; then
  identity=-
  sign_options=(--timestamp=none)
else
  step "Import the certificate"
  import_certificate
  identity="$(find_identity)"
  sign_options=(--timestamp --keychain "$keychain")
  (umask 077 && printf '%s\n' "$APPLE_API_KEY_P8" >"$work/key.p8")
  notary_auth=(--key "$work/key.p8" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER")
fi

step "Sign the app and the command-line binaries"
app_id=com.avantmedia.specforge
xattr -cr "$unsigned" # codesign refuses an app that carries some attributes
sign_code "$app"
sign_code --identifier "$app_id.tui" "$tui"
for path in "$serve" "$serve_x64" "$serve_arm64"; do
  sign_code --identifier "$app_id.serve" "$path"
done
verify_code "$app" "$app/Contents/MacOS/SpecForge" "$app_id" x86_64 arm64
verify_code "$tui" "$tui" "$app_id.tui" x86_64 arm64
verify_code "$serve" "$serve" "$app_id.serve" x86_64 arm64
verify_code "$serve_x64" "$serve_x64" "$app_id.serve" x86_64
verify_code "$serve_arm64" "$serve_arm64" "$app_id.serve" arm64

step "Pack the submissions"
mkdir "$work/cli"
ditto "$unsigned/universal" "$work/cli/universal"
ditto "$unsigned/darwin-x64" "$work/cli/darwin-x64"
ditto "$unsigned/darwin-arm64" "$work/cli/darwin-arm64"
ditto -c -k --keepParent "$app" "$work/app.zip"
ditto -c -k --keepParent "$work/cli" "$work/cli.zip"

if ! $adhoc; then
  step "Notarize the app and the command-line binaries"
  app_submission="$(submit "$work/app.zip")"
  cli_submission="$(submit "$work/cli.zip")"
  await_notarization app "$app_submission"
  await_notarization "command-line binaries" "$cli_submission"
  staple "$app"
  assess "$app" --type execute
fi

step "Build the disk image"
mkdir -p "$out/bundles" "$out/npm-binaries/darwin-x64" "$out/npm-binaries/darwin-arm64"
dmg="$out/bundles/SpecForge_${version}_universal.dmg"
mkdir "$work/dmg"
ditto "$app" "$work/dmg/SpecForge.app"
ln -s /Applications "$work/dmg/Applications"
create_dmg "$work/dmg" "$dmg"
sign "$dmg"
codesign --verify --strict --verbose=2 "$dmg"

if ! $adhoc; then
  verify_developer_id "$dmg" "$(codesign --display --verbose=4 "$dmg" 2>&1)"
  step "Notarize the disk image"
  dmg_submission="$(submit "$dmg")"
  await_notarization "disk image" "$dmg_submission"
  staple "$dmg"
  assess "$dmg" --type open --context context:primary-signature
fi

step "Pack the command-line binaries"
tar -czf "$out/bundles/specforge-tui_${version}_macos-universal.tar.gz" \
  -C "$unsigned/universal" specforge-tui
tar -czf "$out/bundles/specforge-serve_${version}_macos-universal.tar.gz" \
  -C "$unsigned/universal" specforge-serve
cp "$serve_x64" "$out/npm-binaries/darwin-x64/"
cp "$serve_arm64" "$out/npm-binaries/darwin-arm64/"
find "$out" -type f -exec ls -l {} +

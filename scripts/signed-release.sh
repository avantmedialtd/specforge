#!/usr/bin/env bash
# Decide whether a release's macOS artifacts are signed.
#
#   scripts/signed-release.sh <x.y.z> [<site-config.ts>]
#
# Prints `signed=true` or `signed=false`, ready for $GITHUB_OUTPUT. A release is
# signed when FIRST_SIGNED_RELEASE is set and the version is not lower than it.
# Any other shape of the constant is an error, never a silent "unsigned".
set -euo pipefail

fail() { echo "::error::$*" >&2; exit 1; }

version="${1:-}"
config="${2:-"$(dirname "$0")/../site/src/site-config.ts"}"
number='(0|[1-9][0-9]*)'
semver="$number\\.$number\\.$number"

[[ "$version" =~ ^$semver$ ]] || fail "Expected a version like 1.2.3, got '$version'"
[ -r "$config" ] || fail "Cannot read $config"

line="$(grep -E '(const|let|var) +FIRST_SIGNED_RELEASE' "$config" || true)"
pattern="^export const FIRST_SIGNED_RELEASE: string \\| null = (null|'($semver)');\$"
[[ "$line" =~ $pattern ]] ||
  fail "FIRST_SIGNED_RELEASE in $config must be declared once, on one line, as null or 'x.y.z'"

if [ "${BASH_REMATCH[1]}" = null ]; then
  echo "signed=false"
  exit 0
fi

IFS=. read -r -a have <<<"$version"
IFS=. read -r -a first <<<"${BASH_REMATCH[2]}"
for i in 0 1 2; do
  if [ "${have[i]}" -gt "${first[i]}" ]; then break; fi
  if [ "${have[i]}" -lt "${first[i]}" ]; then echo "signed=false"; exit 0; fi
done
echo "signed=true"

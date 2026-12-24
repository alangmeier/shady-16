#!/usr/bin/env bash
# Tests for check-release-version.sh. Run: bash scripts/check-release-version.test.sh
set -uo pipefail

script="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/check-release-version.sh"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
failed=0

# fixture <dir> <cargo version> <pubspec version>
fixture() {
  mkdir -p "$1/app"
  printf '[workspace]\nmembers = ["core"]\n\n[workspace.package]\nversion = "%s"\nedition = "2021"\n' "$2" >"$1/Cargo.toml"
  printf 'name: shady\ndescription: test\nversion: %s\n' "$3" >"$1/app/pubspec.yaml"
}

# expect <case> <exit code> <expected output substring> <tag> <repo>
expect() {
  local name=$1 want_code=$2 want_out=$3 out code
  out=$("$script" "$4" "$5" 2>&1)
  code=$?
  if [ "$code" -eq "$want_code" ] && [[ "$out" == *"$want_out"* ]]; then
    echo "PASS $name"
  else
    echo "FAIL $name (exit $code, output: $out)"
    failed=1
  fi
}

fixture "$tmp/ok" 0.1.0 0.1.0+1
fixture "$tmp/pubspec-differs" 0.1.0 0.2.0+3

expect "matching tag" 0 "0.1.0" v0.1.0 "$tmp/ok"
[ "$("$script" v0.1.0 "$tmp/ok")" = "0.1.0" ] && echo "PASS stdout is the version" || { echo "FAIL stdout is the version"; failed=1; }
[ "$("$script" v0.1.0-rc.1 "$tmp/ok")" = "0.1.0" ] && echo "PASS pre-release tag" || { echo "FAIL pre-release tag"; failed=1; }
expect "tag ahead of Cargo.toml" 1 "::error::" v0.2.0 "$tmp/ok"
expect "pubspec differs" 1 "::error::" v0.1.0 "$tmp/pubspec-differs"
expect "tag without v" 1 "::error::" 0.1.0 "$tmp/ok"

exit $failed

#!/usr/bin/env bash
# Checks that a release tag matches the code's version and prints that version.
#
# Usage: scripts/check-release-version.sh <tag> [repo_root]
#   <tag>        vX.Y.Z or vX.Y.Z-<pre-release>, e.g. v0.1.0 or v0.1.0-rc.1
#   [repo_root]  defaults to the parent of this script's directory
#
# Compares X.Y.Z with [workspace.package] version in Cargo.toml and with
# version in app/pubspec.yaml (without its +build number). Prints X.Y.Z and
# exits 0 when all three agree; otherwise prints a GitHub Actions ::error::
# line and exits 1.
set -euo pipefail

fail() {
  echo "::error::$*" >&2
  exit 1
}

[ $# -ge 1 ] || fail "Usage: $0 <tag> [repo_root]"
tag=$1
root=${2:-"$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"}

if ! [[ "$tag" =~ ^v([0-9]+\.[0-9]+\.[0-9]+)(-[0-9A-Za-z.-]+)?$ ]]; then
  fail "Tag '$tag' is not a release tag (expected vX.Y.Z or vX.Y.Z-rc.N)."
fi
version=${BASH_REMATCH[1]}

# `version = "…"` inside the [workspace.package] table.
cargo=$(sed -n '/^\[workspace\.package\]/,/^\[/{s/^version *= *"\([^"]*\)".*/\1/p;}' "$root/Cargo.toml" | head -n1)
[ -n "$cargo" ] || fail "No [workspace.package] version found in $root/Cargo.toml."

pubspec=$(sed -n 's/^version: *\([^+ ]*\).*/\1/p' "$root/app/pubspec.yaml" | head -n1)
[ -n "$pubspec" ] || fail "No version found in $root/app/pubspec.yaml."

[ "$cargo" = "$version" ] || fail "Tag $tag is version $version, but Cargo.toml says $cargo."
[ "$pubspec" = "$version" ] || fail "Tag $tag is version $version, but app/pubspec.yaml says $pubspec."

echo "$version"

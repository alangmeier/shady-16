#!/usr/bin/env bash
# Checks that a built web app loads its drawing engine and fonts from the Shady 16 server, not
# from Google's. Usage: scripts/check-web-build.sh app/build/web
set -euo pipefail

web=${1:?usage: check-web-build.sh <build/web directory>}

require() {
  local file=$1 text=$2 hint=$3
  if ! grep -qF -- "$text" "$web/$file"; then
    echo "$web/$file: $text is missing; $hint" >&2
    exit 1
  fi
}

require flutter_bootstrap.js '"useLocalCanvasKit":true' "build with --no-web-resources-cdn"
require flutter_bootstrap.js 'canvasKitBaseUrl: "canvaskit/"' "see app/web/flutter_bootstrap.js"
require flutter_bootstrap.js 'fontFallbackBaseUrl: "fallback-fonts/"' "see app/web/flutter_bootstrap.js"
require assets/FontManifest.json '"family":"Roboto"' "build with --no-web-resources-cdn"
test -s "$web/canvaskit/canvaskit.wasm" || { echo "$web/canvaskit/canvaskit.wasm is missing" >&2; exit 1; }
echo "$web loads everything from its own server"

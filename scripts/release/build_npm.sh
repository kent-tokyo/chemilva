#!/usr/bin/env bash
# Build the npm package @kent-tokyo/chemilva into crates/chemilva-wasm/pkg.
# Usage: scripts/release/build_npm.sh [--release|--dev]
# Uses wasm-pack from PATH, or downloads it on x86_64 Linux.
set -euo pipefail
cd "$(dirname "$0")/../.."

if ! command -v wasm-pack >/dev/null; then
  name=wasm-pack-v0.15.2-x86_64-unknown-linux-musl
  tools=$(mktemp -d)
  trap 'rm -rf "$tools"' EXIT
  curl -sSfL --retry 3 -o "$tools/wasm-pack.tgz" \
    "https://github.com/wasm-bindgen/wasm-pack/releases/download/v0.15.2/$name.tar.gz"
  echo "2de6f571dc0dcaa5e141930310b2ac63be16d93712f74897c110399a16203adf  $tools/wasm-pack.tgz" | sha256sum -c -
  tar xzf "$tools/wasm-pack.tgz" -C "$tools"
  PATH="$tools/$name:$PATH"
fi

crate=crates/chemilva-wasm
wasm-pack build "$crate" --target web --scope kent-tokyo "${1:---release}" --out-dir pkg -- --locked
cp LICENSE-MIT LICENSE-APACHE NOTICE THIRD_PARTY_NOTICES.md "$crate/pkg/"
node -e '
  const fs = require("fs");
  const path = process.argv[1];
  const pkg = JSON.parse(fs.readFileSync(path, "utf8"));
  pkg.name = "@kent-tokyo/chemilva";
  // The commit the package is built from, so that a re-run of a release can
  // tell whether a published version belongs to it (check_npm_published.py).
  if (process.env.GITHUB_SHA) pkg.gitHead = process.env.GITHUB_SHA;
  pkg.files = [...new Set([...pkg.files, "LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "THIRD_PARTY_NOTICES.md"])];
  fs.writeFileSync(path, JSON.stringify(pkg, null, 2) + "\n");
' "$crate/pkg/package.json"

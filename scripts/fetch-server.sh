#!/usr/bin/env bash
# Populate a project-local dependency cache in a network-enabled shell.
set -euo pipefail
cd "$(dirname "$0")/.."
for prefix in SOROCRYPT VERACRYPT; do
  for key in SIGNING_PROPERTIES KEYSTORE_PATH KEYSTORE_PASSWORD KEY_ALIAS KEY_PASSWORD KEYSTORE_BASE64; do
    unset "${prefix}_${key}"
  done
done
if [[ -f $HOME/.config/sorola/build-env.sh ]]; then source "$HOME/.config/sorola/build-env.sh"; fi
renice 15 -p $$ >/dev/null
ionice -c3 -p $$
export CARGO_HOME="$PWD/.cache/cargo" GRADLE_USER_HOME="$PWD/.cache/gradle" npm_config_cache="$PWD/.cache/npm"
export CARGO_BUILD_JOBS=2
mkdir -p "$CARGO_HOME"
cargo fetch
cargo fetch --manifest-path apps/desktop/src-tauri/Cargo.toml
(cd apps/desktop && npm install --ignore-scripts --no-audit --no-fund)
if [[ -f apps/android/settings.gradle.kts ]]; then
  (cd apps/android && bash gradlew --no-daemon --max-workers=2 :app:prefetchAndroid)
fi

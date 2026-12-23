#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ -f $HOME/.config/sorola/build-env.sh ]]; then
  source "$HOME/.config/sorola/build-env.sh"
fi
for prefix in SOROCRYPT VERACRYPT; do
  for key in SIGNING_PROPERTIES KEYSTORE_PATH KEYSTORE_PASSWORD KEY_ALIAS KEY_PASSWORD KEYSTORE_BASE64; do
    unset "${prefix}_${key}"
  done
done
export RUSTUP_TOOLCHAIN=stable
case "${1:-cli}" in
  cli)
    python3 scripts/locales.py
    python3 tests/locales.py
    python3 tests/fixture.py
    cargo test --workspace --release
    cargo clippy --workspace --all-targets
    cargo build --release -p sorocrypt
    ./target/release/sorocrypt --lang fi --help
    ;;
  desktop)
    cd apps/desktop
    if [[ -f package-lock.json ]]; then npm ci; else npm install; fi
    npm run desktop
    ;;
  *) echo "Usage: $0 [cli|desktop]" >&2; exit 2 ;;
esac

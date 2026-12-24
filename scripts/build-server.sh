#!/usr/bin/env bash
# Build locally with bounded parallelism. Only the explicit release path signs.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:-check}
signing=""
if [[ $mode == android-release ]]; then signing=${SOROCRYPT_SIGNING_PROPERTIES:-}; fi
for prefix in SOROCRYPT VERACRYPT; do
  for key in SIGNING_PROPERTIES KEYSTORE_PATH KEYSTORE_PASSWORD KEY_ALIAS KEY_PASSWORD KEYSTORE_BASE64; do
    unset "${prefix}_${key}"
  done
done
if [[ -f $HOME/.config/sorola/build-env.sh ]]; then source "$HOME/.config/sorola/build-env.sh"; fi
renice 15 -p $$ >/dev/null
ionice -c3 -p $$
export CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1 RUSTUP_TOOLCHAIN=stable
export CARGO_HOME="$PWD/.cache/cargo" GRADLE_USER_HOME="$PWD/.cache/gradle" npm_config_cache="$PWD/.cache/npm"
export CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_DEBUG=0
export ANDROID_USER_HOME="$PWD/.cache/android-home"
export XDG_CACHE_HOME="$PWD/.cache/xdg"
unset ANDROID_SDK_HOME
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["workspace"]["package"]["version"])')
dest="$PWD/artifacts/$version"
mkdir -p "$dest" "$ANDROID_USER_HOME" "$XDG_CACHE_HOME"
if [[ $mode != all ]]; then
  exec 9>.cache/build.lock
  if ! flock -n 9; then echo "Waiting for the previous SoroCrypt build…"; fi
  flock -w 3600 9 || { echo 'Another build is still running.' >&2; exit 1; }
fi
finish() {
  local rc=$?
  cd "$dest"
  find . -maxdepth 1 -type f ! -name '*.md' ! -name SHA256SUMS -printf '%f\0' | sort -z | xargs -0r sha256sum > SHA256SUMS
  if [[ ! -e BUILD-REPORT.md ]]; then echo '# Server builds' > BUILD-REPORT.md; fi
  printf '\n- %s · %s · %s · exit %s\n' "$(date -u +%FT%TZ)" "$revision" "$mode" "$rc" >>BUILD-REPORT.md
  exit "$rc"
}
revision=$(git rev-parse --short HEAD)
trap finish EXIT
cp docs/TESTAUSOHJE.md "$dest"
if [[ ! -f $dest/TEST-REPORT.md ]]; then echo '# Test runs' > "$dest/TEST-REPORT.md"; fi
if (( $(awk '/MemAvailable/{print $2}' /proc/meminfo) < 3145728 || $(df -Pk .|awk 'END{print $4}') < 8388608 )); then
  echo 'Insufficient build headroom (3 GiB available memory, 8 GiB disk).' >&2; exit 1
fi
desktop_deps() {
  if [[ ! -x node_modules/.bin/tauri || ! -x node_modules/.bin/tsc || ! -f node_modules/.package-lock.json ]]; then
    npm ci --no-fund --no-audit
  elif [[ package-lock.json -nt node_modules/.package-lock.json ]]; then
    # A product version bump alone doesn't require reinstalling dependencies.
    node -e 'const a=require("./package-lock.json").packages,b=require("./node_modules/.package-lock.json").packages;
      for(const [key,p] of Object.entries(a))if(key&&(!p.optional||b[key])&&b[key]?.integrity!==p.integrity)process.exit(1)' ||
      npm ci --no-fund --no-audit
  fi
}
case "$mode" in
  check)
    bash scripts/install-server.sh --check
    python3 scripts/locales.py
    python3 tests/locales.py
    python3 tests/fixture.py
    python3 tests/updates.py
    python3 tests/check_sources.py
    cargo fmt --all -- --check
    cargo fmt --manifest-path apps/desktop/src-tauri/Cargo.toml -- --check
    cargo test --workspace --locked --release
    cargo clippy --workspace --release --locked --all-targets
    (cd apps/desktop; desktop_deps; npm run build; cd src-tauri; cargo clippy --release --locked --all-targets)
    node --experimental-default-type=module tests/search.mjs
    node --experimental-default-type=module tests/pdf.mjs
    for project in . apps/desktop/src-tauri; do
      (cd "$project"; cargo audit; cargo deny check advisories bans sources)
    done
    echo "- $revision · full check passed" >> "$dest/TEST-REPORT.md"
    ;;
  cli)
    cargo build --locked --release -p sorocrypt
    target/release/sorocrypt --lang fi --help
    install -m755 target/release/sorocrypt "$dest/sorocrypt"
    ;;
  desktop)
    cd apps/desktop
    desktop_deps
    npm run desktop -- --bundles deb
    install -m755 src-tauri/target/release/sorocrypt-desktop "$dest/SoroCrypt-$version-linux-amd64"
    cp src-tauri/target/release/bundle/deb/*_"$version"_amd64.deb "$dest/"
    if npm run desktop -- --bundles appimage; then
      cp src-tauri/target/release/bundle/appimage/*"$version"*.AppImage "$dest/"
    else echo '- AppImage unavailable' >> "$dest/BUILD-REPORT.md"; fi
    ;;
  android-debug|android-release)
    if [[ $mode == android-release ]]; then
      [[ $signing == /* && -f $signing && -r $signing ]] || { echo 'Missing SOROCRYPT_SIGNING_PROPERTIES' >&2; exit 1; }
    fi
    cargo build --release --locked -p sorocrypt-mobile --lib
    cargo run --release --locked -p sorocrypt-mobile --features bindings --bin bindgen -- generate \
      --library target/release/libsorocrypt_mobile.so --language kotlin --no-format --out-dir apps/android/app/src/main/java
    targets=(-t arm64-v8a)
    if [[ ${SOROCRYPT_EXTRA_ABIS:-0} == 1 ]]; then targets+=(-t armeabi-v7a -t x86_64); fi
    cargo ndk "${targets[@]}" -P 26 -o apps/android/app/src/main/jniLibs build -p sorocrypt-mobile --lib --release --locked
    cd apps/android
    gradle=(bash gradlew --max-workers=2 --no-daemon --no-configuration-cache)
    if [[ ${CARGO_NET_OFFLINE:-false} == true ]]; then gradle+=(--offline); fi
    if [[ $mode == android-release ]]; then
      SOROCRYPT_SIGNING_PROPERTIES="$signing" "${gradle[@]}" :app:assembleRelease
    else
      "${gradle[@]}" --stacktrace :app:assembleDebug
    fi
    variant=${mode#android-}
    apk="app/build/outputs/apk/$variant/app-$variant.apk"
    "$ANDROID_HOME/build-tools/35.0.0/apksigner" verify --verbose "$apk"
    cp "$apk" "$dest/SoroCrypt-$version-$variant.apk"
    ;;
  windows)
    if ! command -v cargo-xwin >/dev/null || ! command -v makensis >/dev/null; then
      echo 'Missing cargo-xwin or NSIS. Use scripts/build-windows.ps1 on Windows.' >&2; exit 1
    fi
    cd apps/desktop
    desktop_deps
    npm run desktop -- --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis
    out=src-tauri/target/x86_64-pc-windows-msvc/release
    cp "$out/sorocrypt-desktop.exe" "$dest/SoroCrypt.exe"
    cp "$out"/bundle/nsis/*.exe "$dest/"
    ;;
  all)
    result=0
    for part in check cli android-debug desktop windows; do
      bash scripts/build-server.sh "$part" || result=1
    done
    exit "$result"
    ;;
  *) echo "Usage: $0 check|cli|desktop|android-debug|android-release|windows|all" >&2; exit 2 ;;
esac

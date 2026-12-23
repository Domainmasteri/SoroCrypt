#!/usr/bin/env bash
# Ubuntu 24.04 amd64. Run as the build user, never with sudo bash.
set -euo pipefail
trap 'echo "Asennus keskeytyi rivillä $LINENO. Korjaa yllä näkyvä virhe ja aja skripti uudelleen." >&2' ERR
die() { printf '%s\n' "$*" >&2; exit 1; }
case "${1:-}" in
  --check) check_only=1 ;;
  --audit-tools) check_only=2 ;;
  "") check_only=0 ;;
  *) die "Käyttö: bash $0 [--check|--audit-tools]" ;;
esac
[[ $EUID != 0 ]] || die 'Aja tavallisena käyttäjänä. Skripti pyytää tarvittaessa sudo-oikeudet.'
# Signing configuration is not needed during installation.
for prefix in SOROCRYPT VERACRYPT; do
  for key in SIGNING_PROPERTIES KEYSTORE_PATH KEYSTORE_PASSWORD KEY_ALIAS KEY_PASSWORD KEYSTORE_BASE64; do
    unset "${prefix}_${key}"
  done
done
export JAVA_HOME=/usr/lib/jvm/java-17-openjdk-amd64
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
[[ $ANDROID_HOME = /* ]] || die 'ANDROID_HOME tarvitsee absoluuttisen polun.'
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.0.12077973"
export PATH="$HOME/.cargo/bin:$JAVA_HOME/bin:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/build-tools/35.0.0:$PATH"
targets=(aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android)
envfile="$HOME/.config/sorola/build-env.sh"

check_tools() {
  local problem=0 tool target installed
  for tool in java javac sdkmanager apksigner adb cmake ninja clang++ rustup rustc cargo cargo-ndk node npm python3 pkg-config; do
    if ! command -v "$tool" >/dev/null; then echo "Puuttuu: $tool"; problem=1; fi
  done
  for tool in "$JAVA_HOME/bin/javac" "$ANDROID_HOME/platforms/android-35/android.jar" \
      "$ANDROID_HOME/build-tools/35.0.0/apksigner" "$ANDROID_HOME/cmake/3.22.1/bin/cmake" \
      "$ANDROID_NDK_HOME/source.properties"; do
    if [[ ! -s $tool ]]; then echo "Puuttuu: ${tool#"$ANDROID_HOME"/}"; problem=1; fi
  done
  if command -v rustup >/dev/null; then
    installed=$(rustup target list --installed --toolchain stable 2>/dev/null || true)
    for target in "${targets[@]}"; do
      if ! grep -Fxq "$target" <<<"$installed"; then echo "Puuttuu: $target"; problem=1; fi
    done
  fi
  if ! pkg-config --exists webkit2gtk-4.1 gtk+-3.0 openssl 2>/dev/null; then
    echo 'Taurin kehityskirjastoja puuttuu.'; problem=1
  fi
  (( problem == 0 )) || return 1
  javac -version
  grep -m1 "^Pkg.Revision" "$ANDROID_HOME/cmdline-tools/latest/source.properties"
  apksigner version
  rustc +stable --version
  cargo +stable ndk --version
  node --version
  npm --version
  echo 'Rakennustyökalujen tarkistus valmis.'
}
if (( check_only == 2 )); then
  export CARGO_BUILD_JOBS=2
  renice 15 -p $$ >/dev/null
  ionice -c3 -p $$
  for tool in cargo-audit cargo-deny; do
    command -v "$tool" >/dev/null || cargo +stable install "$tool" --locked
  done
  exit
fi
if (( check_only )); then
  trap - ERR
  check_tools
  exit
fi
. /etc/os-release
[[ $ID == ubuntu && $VERSION_ID == 24.04 && $(uname -m) == x86_64 ]] ||
  die 'Tämä asennus on tarkoitettu Ubuntu 24.04 x86_64 -palvelimelle.'

echo '1/4  JDK 17, Android-komentorivityökalut ja käännöskirjastot'
packages=(openjdk-17-jdk-headless ca-certificates curl wget unzip zip git build-essential
  cmake ninja-build clang pkg-config libssl-dev python3 libsodium23 libargon2-1
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf
  libxdo-dev libgtk-3-dev file xz-utils)
if ! command -v npm >/dev/null || ! command -v node >/dev/null; then
  packages+=(nodejs npm)
fi
find_manager() {
  local binary
  for binary in "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" \
      "$ANDROID_HOME"/cmdline-tools/*/bin/sdkmanager /usr/lib/android-sdk/cmdline-tools/*/bin/sdkmanager; do
    if [[ -x $binary ]]; then printf '%s\n' "$binary"; return 0; fi
  done
  return 1
}
if ! find_manager >/dev/null; then packages+=(google-android-cmdline-tools-13.0-installer); fi
sudo apt-get update
sudo apt-get install --no-remove -y "${packages[@]}"
mkdir -p "$ANDROID_HOME"
[[ -w $ANDROID_HOME ]] || die 'SDK-hakemistoon ei voi kirjoittaa. Valitse käyttäjän oma ANDROID_HOME.'
manager=$(find_manager) || die 'sdkmanager puuttuu. Tarkista Ubuntu multiverse ja Android-työkalujen asennus.'

echo '2/4  Android SDK 35, Build Tools, CMake ja NDK. Lue lisenssiehdot ja vastaa kysymyksiin.'
"$manager" --sdk_root="$ANDROID_HOME" --licenses
components=(platform-tools 'platforms;android-35' 'build-tools;35.0.0' 'ndk;27.0.12077973' 'cmake;3.22.1')
if [[ ! -x $ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager ]]; then
  components+=('cmdline-tools;latest')
fi
"$manager" --sdk_root="$ANDROID_HOME" "${components[@]}"

echo '3/4  Rust ja Android-käännöskohteet'
if ! command -v rustup >/dev/null; then
  tmp=$(mktemp -d)
  trap 'rm -f "$tmp/rustup-init.sh"; rmdir "$tmp"' EXIT
  curl --proto '=https' --tlsv1.2 -fsSL --retry 3 https://sh.rustup.rs -o "$tmp/rustup-init.sh"
  sh "$tmp/rustup-init.sh" -y --no-modify-path --profile minimal --default-toolchain stable
fi
rustup toolchain install stable --profile minimal --component rustfmt,clippy
if ! rustup default >/dev/null 2>&1; then rustup default stable; fi
rustup target add --toolchain stable "${targets[@]}"
if ! command -v cargo-ndk >/dev/null; then cargo +stable install cargo-ndk --locked; fi

echo '4/4  Ympäristö ja tarkistus'
mkdir -p "$(dirname "$envfile")"
{
  printf 'export JAVA_HOME=%q\nexport ANDROID_HOME=%q\n' "$JAVA_HOME" "$ANDROID_HOME"
  cat <<'ENV'
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/27.0.12077973"
export PATH="$HOME/.cargo/bin:$JAVA_HOME/bin:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/build-tools/35.0.0:$PATH"
ENV
} > "$envfile"
line='[ ! -f "$HOME/.config/sorola/build-env.sh" ] || . "$HOME/.config/sorola/build-env.sh"'
if ! grep -Fqx "$line" "$HOME/.bashrc" 2>/dev/null; then
  printf '\n# Sorola build tools\n%s\n' "$line" >> "$HOME/.bashrc"
fi
check_tools
echo 'Valmis. Nykyiseen komentotulkkiin: source ~/.config/sorola/build-env.sh'

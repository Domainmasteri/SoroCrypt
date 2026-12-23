#!/usr/bin/env bash
# Host JVM smoke test. Run after generating bindings and fetching AGP libraries.
set -euo pipefail
cd "$(dirname "$0")/.."
cache=.cache/gradle/caches/modules-2/files-2.1
classpath=$(find "$cache" -name '*.jar' | grep -E '/(kotlin-compiler-embeddable|kotlin-stdlib|kotlin-reflect|trove4j|annotations|kotlinx-coroutines-core-jvm|kotlin-script-runtime)/' | paste -sd:)
jna=$(find "$ANDROID_HOME/cmdline-tools/latest/lib" -name 'jna-[0-9]*.jar' | head -1)
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
java -XX:ActiveProcessorCount=2 -Xmx768m -cp "$classpath" org.jetbrains.kotlin.cli.jvm.K2JVMCompiler \
  -no-stdlib -no-reflect -jvm-target 17 -classpath "$classpath:$jna" -d "$out" \
  apps/android/app/src/main/java/uniffi/sorocrypt_mobile/*.kt tests/Interop.kt
java -XX:ActiveProcessorCount=2 -Xmx512m -Djna.library.path="$PWD/target/release" -Djna.tmpdir="$out" \
  -cp "$out:$classpath:$jna" InteropKt

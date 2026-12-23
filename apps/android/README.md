# Android release signing

Only the [Gradle signing script](gradle/release-signing.gradle) exists at this
stage. There is no SoroCrypt Android application module or wrapper yet. When
adding the Compose application under apps/android/app, apply the script after
the Android application plugin in app/build.gradle.kts. Keep the release
signing configuration owned by this script.

```kotlin
apply(from = rootProject.file("gradle/release-signing.gradle"))
```

Use a trusted environment with SOROCRYPT_SIGNING_PROPERTIES exported as an
absolute path to an external keystore.properties file. Java Properties fields
are storeFile, storePassword, keyAlias and keyPassword. Relative storeFile paths
resolve against the properties file's directory. Absolute paths are supported.
Never use a debug key for release. The standard debug alias and debug.keystore
are rejected. Keep credentials outside Git. Avoid shell tracing, Gradle debug
logging and build scans. Test community branches without signing access.

When the properties variable is unset, CI may supply SOROCRYPT_KEYSTORE_PATH,
SOROCRYPT_KEYSTORE_PASSWORD, SOROCRYPT_KEY_ALIAS and SOROCRYPT_KEY_PASSWORD
together. Use an absolute CI path. An invalid properties file blocks release
even if CI variables exist. Debug should build with all signing variables unset.

After the app module, SDK, compatible JDK, Rust targets and wrapper are in place,
run from apps/android with Android Build Tools on PATH.

```bash
test -n "$SOROCRYPT_SIGNING_PROPERTIES" && test -r "$SOROCRYPT_SIGNING_PROPERTIES"
./gradlew :app:checkReleaseSigningInputs --no-configuration-cache --no-daemon
./gradlew :app:assembleRelease --no-configuration-cache --no-daemon &&
  apksigner verify --verbose app/build/outputs/apk/release/app-release.apk
```

The input check covers required fields and file readability. Verify the signed
artifact with [apksigner](https://developer.android.com/tools/apksigner) and
confirm the expected signer before distribution. No APK has been built yet.

# SoroCrypt for Android

The Kotlin/Compose client uses Material 3, minSdk 26, compile/target 35, JDK 17, AGP 8.7.3, Kotlin 2.0.21, NDK 27.0.12077973 and the shared Rust library. The Bash wrapper checks the published [Gradle checksums](https://gradle.org/release-checksums/) for the 8.11.1 wrapper JAR and distribution. The first run downloads these outside version control.

From the repository root, use a network-enabled build shell for dependency resolution. Gradle also needs local sockets even in offline mode.

```bash
bash scripts/install-server.sh --check
bash scripts/fetch-server.sh
bash scripts/build-server.sh android-debug
# Optional multi-ABI test build
SOROCRYPT_EXTRA_ABIS=1 bash scripts/build-server.sh android-debug
```

The build generates Kotlin bindings with the pinned UniFFI version and builds the native library with cargo-ndk. The default target is arm64-v8a. The optional targets are x86_64 and armeabi-v7a. Always run the top-level script before using Android Studio so generated bindings and libraries match. The [OnePlus checklist](../../docs/TESTAUSOHJE.md) covers transfer between desktop and Android.

## Document providers

The app requests no broad storage or network permissions. Incoming encrypted vaults are copied to a fresh app-private folder or file under noBackupFilesDir. The external source remains unchanged. Treat providers as sequential streams with no guaranteed seek or atomic replace. Readability and writability are checked on actual documents and every operation must also succeed. Never reinterpret a content URI as a path. Unknown lengths, automatically renamed outputs or providers that reject nested directories can cause a failed operation. Import reads exact byte counts through callbacks and verifies EOF. Plaintext export writes authenticated chunks directly to fresh documents inside a unique directory. A failed transfer can leave an INCOMPLETE marker. Check exported content independently.

Save encrypted copy converts into app-private ciphertext first. Only the authenticated live object set is copied to the provider. The new folder contains one file or the index and blocks. Wait for the provider transfer to finish. Verify by reopening the destination before removing any local data. App uninstall removes internal copies. No sync, in-place provider replacement or updater is enabled.

## Release signing

Only use reviewed code in a trusted, interactive build account with SOROCRYPT_SIGNING_PROPERTIES exported as an absolute path to the external keystore.properties file. The four Java Properties keys are storeFile, storePassword, keyAlias and keyPassword. Relative storeFile paths resolve against the properties directory. Keep both files outside the checkout. Never use a debug key for release. Do not enable tracing, debug logging or build scans.

```bash
bash scripts/build-server.sh android-release
```

The script removes both projects' signing variables for ordinary builds, including all. It supplies the SoroCrypt properties path only to the release Gradle subprocess. The Gradle script retains the four-variable legacy fallback for standalone builds. The server command requires the properties file. It checks signatures with apksigner before collecting APKs in artifacts/0.3.1-alpha. Verify signer identity independently before distribution.

## Alpha 3 additions

Create with a selected SAF tree to publish new encrypted versions after changes. Keep the private working copy. A provider can revoke access. Re-select the folder if needed. The external action on an unlocked local vault also attaches a destination for an older private vault. The explicit encrypted copy action is a one-time export. The app attempts to retain tree grants and compares the written generation byte for byte. Older generations stay intact.

The system biometric prompt is optional for password-only vaults on API 30+ with strong biometric hardware and an authentication-bound Android Keystore key. Enrollment needs the password again. The device does not store a password. AndroidX Biometric is not bundled. Test with a disposable vault and recheck normal opening after biometric enrollment changes.

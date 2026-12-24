# Platform support · 0.3.1-alpha

Evidence is cumulative within a cell. P planned, S implemented in source, B built, A automated host checks, D exercised on the named device or OS, U untested there. Host Rust and JVM tests do not count as mobile or Windows evidence. D on Linux refers to the CLI or tests, never a graphical walkthrough. The OnePlus report refers to 0.2.

| Feature | Android | Windows | Linux | macOS | iOS |
|---|---|---|---|---|---|
| Rust core, v1 reader | S B U | S U | S B A D | P | P |
| v2 slots and key files | S B U | S U | S B A | P | P |
| Batch move, copy, delete | S B U | S U | S B A | P | P |
| Search and previews | S B U | S U | S B A | P | P |
| Vault list and user settings | S B U | S U | S U | P | P |
| Local vault removal | S B U | S U | S B A | P | P |
| Vault rename and location changes | S B U | S U | S B A | P | P |
| PDF reading and text editing | S B U | S U | S B A | P | P |
| SAF generation copies | S B U | — | — | — | — |
| Hardware-bound quick unlock | S B U | P | P | P | P |
| Supplementary biometrics | P | P | P | P | P |
| Physical cross-device transfer | U | U | U | P | P |

Android B denotes the compiled Compose sources and arm64-v8a library. Linux A covers Rust tests and JavaScript search, line-ending and PDF parsing tests. The synthetic PDF test checks two pages without exercising a graphical renderer. Check artifacts/0.3.1-alpha/BUILD-REPORT.md for installer evidence. No successful installation or graphical acceptance is implied. Android uses framework BiometricPrompt on API 30+ and requires hardware-backed strong biometric enforcement. No Linux keyring fallback. A TPM policy with user presence and invalidation still requires review. Windows Hello, Keychain and Secure Enclave integrations remain planned.

## Platform integration review

* [Android BiometricPrompt](https://developer.android.com/identity/sign-in/biometric-auth) documents binding authentication to a cryptographic operation. This client uses the system API, refuses unsupported hardware and always retains portable password recovery.
* [Windows Hello](https://learn.microsoft.com/en-us/windows/apps/develop/security/windows-hello) describes device credentials for authentication. Before shipping an adapter, demonstrate per-use authorization to unwrap local material with hardware protection. A user-consent result on its own cannot unlock a vault.
* [systemd-creds](https://www.freedesktop.org/software/systemd/man/250/systemd-creds.html) supports machine and TPM binding. Machine binding alone does not meet the project's per-use strong biometric requirement. No machine secret or plain keyring fallback is enabled.
* [ImageDecoder](https://developer.android.com/reference/android/graphics/ImageDecoder) offers sampling during decoding. Evaluate it for HEIF on physical devices with an authenticated in-memory source, cancellation, dimension checks and no disk cache. Current Rust decoding checks dimensions and byte limits before decoding, then resizes the full raster. CPU and memory measurements on phones are still needed.

## Local packaging evidence

The server produced an ARM64 debug APK with SDK tools after the Gradle socket failure. Its debug signing certificate matched the previous APK. The production Gradle release path needs a login shell that supports local sockets. Ubuntu amd64 CLI, desktop ELF and DEB built. AppImage tooling and Windows build tools were unavailable. See the local package reports for the exact build paths and gaps.

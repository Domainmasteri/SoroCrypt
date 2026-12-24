# SoroCrypt maintenance

Read ROADMAP.md, SECURITY.md and FORMAT.md before changing the core. Current test build is 0.3.1-alpha. 0.4 storage experiments live in crates/storage. Network adapters are pending. Include tests/pdf.mjs with the desktop checks. Start by checking status and preserving local changes. Keep source and technical docs in English. Report to the project owner in Finnish.

* Keep builds on the server. Use scripts/install-server.sh --check and scripts/build-server.sh. Do not re-enable GitHub Actions without owner approval.
* Use only synthetic fixtures. No production services, real disks, real secrets, password arguments, telemetry or plaintext vault staging.
* Keep all client cryptography in Rust. Never bypass authentication or silently overwrite exports. Keep old compatibility fixtures and document format changes.
* Keep locales in sync. Run python3 scripts/locales.py, python3 tests/locales.py and python3 tests/fixture.py. See CONTRIBUTING.md for Rust and desktop commands.
* Both Cargo roots have committed lockfiles. The server uses project-local caches. Run scripts/fetch-server.sh in a network-enabled shell before offline work. Gradle also needs local sockets. Use the build lock and keep heavy checks sequential on this shared host.
* Test scripts/test-bindings.sh on Linux, tests/cli_roundtrip.py after building the CLI and the ignored large_tree test separately. Keep the synthetic JVM and CLI checks distinct from GUI and phone acceptance. See ROADMAP.md and the local reports under artifacts/0.3.1-alpha.
* The Android app applies apps/android/gradle/release-signing.gradle. Use SOROCRYPT_SIGNING_PROPERTIES only in trusted explicit android-release builds. Never print, create, copy or alter release signing material. Keep all mode free of release credentials.
* Update ROADMAP.md and this handoff when scope or verification changes. Keep the owner’s Finnish checklist at ../SoroCrypt-kehitys/SoroCrypt-roadmap.md aligned when available. Keep local commits focused. No release, license selection or force-push without owner direction.

## Permanent portability requirements

SoroCrypt is a cross-platform suite. Implement every format feature in the shared Rust core. Vaults and binary key files must travel unchanged across supported systems. Keep old readers and require compatibility tests before adopting a new format. Never remove originals during conversion. Extend all applicable active UIs together and put every new label in every supported catalog. Local device conveniences must preserve portability. Record build and test evidence per platform in [PLATFORM_SUPPORT](docs/PLATFORM_SUPPORT.md). A feature demonstrated on only one platform is not generally complete.

The 0.3.1-alpha desktop and Android sources use the v2 credential routes and keep v1 support. CLI creation remains v1. Before touching authentication read CRYPTOGRAPHY.md and THREAT_MODEL.md. The Android registry stores locations and status for encrypted snapshots. Preserve the debug identity for updates. Check real Android and Windows behavior separately. See docs/TESTAUSOHJE.md for the transfer matrix. Never re-use a real user's secrets for tests.

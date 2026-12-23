# SoroCrypt maintenance

Read ROADMAP.md, SECURITY.md and FORMAT.md before changing the core. Current target is 0.1.0-alpha. Start by checking status and preserving local changes. Keep source and technical docs in English. Report to the project owner in Finnish.

* Keep builds on the server. Use scripts/install-server.sh --check and scripts/build-server.sh. Do not re-enable GitHub Actions without owner approval.
* Use only synthetic fixtures. No production services, real disks, real secrets, password arguments, telemetry or plaintext vault staging.
* Keep all client cryptography in Rust. Never bypass authentication or silently overwrite exports. Keep old compatibility fixtures and document format changes.
* Keep locales in sync. Run python3 scripts/locales.py, python3 tests/locales.py and python3 tests/fixture.py. See CONTRIBUTING.md for Rust and desktop commands.
* The initial environment had no cargo, rustc, webview or registry access. Review actual tool availability anew. Run both Rust builds and commit reviewed locks when available. Do not infer platform support from source or fixture checks.
* Update ROADMAP.md and this handoff when scope or verification changes. Keep local commits focused. No release, license selection or force-push without owner direction.

* Android signing integration is staged in apps/android/gradle. Apply it when creating the app module. Use SOROCRYPT_SIGNING_PROPERTIES only in trusted builds and never print, create, copy or alter signing material.

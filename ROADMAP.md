# Roadmap

## 0.1.0-alpha development snapshot

Implemented in source: Rust single and chunked local layouts, authenticated manifest, append-only imports, full export, list, verify, four conversion directions, password rewrap, CLI and Tauri forms. Five shared translations, theme preferences, list/grid, search and sorting. Local verification covers TypeScript compilation, catalog validation and the independent Linux fixture. Rust, Tauri runtime and non-Linux behavior remain unverified.

## Next milestones in order

1. Build on a network-enabled toolchain, commit reviewed dependency locks, run fmt, clippy, tests, audit and deny in both Cargo roots. Run scripts/build-server.sh locally. GitHub Actions builds are disabled. Run the README scenario on Linux and Windows and compare bytes. Measure RSS, Argon2id and several block sizes. Add forced interruption, low disk, deep tree and adversarial filesystem tests.
2. Bound import metadata during traversal, harden filesystem handles, add space checks, safe conversion resume, cancellation, progress, read-only diagnostics and recovery to new destinations. Design random access, partial writes, compaction, safe cleanup and explicit confirmed moves. Add key rotation and opt-in recovery only after review.
3. Exercise desktop IPC and accessibility with native speakers. Improve error categories and path selection. Add multiple selection, drag and drop, optional private previews, media, favorites and session locking.
4. Android Compose and UniFFI, then storage backends, conflict-safe hybrid sync and independent backups per ARCHITECTURE.md.
5. Native mounts, sharing, platform disk management in isolated images, iOS and macOS integration.
6. Independent review, remediation, compatibility and restoration evidence, signed builds and updates before stable release.

Android signing preparation is documented in [apps/android](apps/android/README.md). The application module and native build tests remain outstanding.

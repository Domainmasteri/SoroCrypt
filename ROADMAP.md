# Roadmap

## 0.3.0-alpha · local tests

See [platform evidence](docs/PLATFORM_SUPPORT.md) and [manual tests](docs/TESTAUSOHJE.md). The two graphical clients now support internal batch transfers, scoped search, image viewing, portable credentials, separate rotated copies and authenticated local deletion. Android has a local registry, external generation copies and a password-only quick unlock adapter. Keep synthetic originals. The 0.2 fixture remains a required compatibility check.

## Next implementation work · reviewed 2026-12-24

The first unstarted milestone is **0.4.0-alpha · cloud storage integrations**. The latest local packages remain 0.3.0-alpha. Android SAF handles encrypted snapshots through a system picker. Direct cloud integrations are still design work.

### 0.3 follow-up

Implement vault-level rename and relocation, distinct from renaming entries inside a vault. Reopen and verify a new copy before switching the registry. Preserve the source on failure. Track the remaining verification work below. The host reports record 19 Rust tests, CLI and JVM acceptance, an SDK-built ARM64 debug APK, Linux amd64 executable and DEB. Windows, release APK, AppImage and dependency checks remain open.

### 0.4 first deliverable

- [ ] Define a shared Rust storage interface for encrypted reads, create-only object writes, capability discovery and conditional index publication. See [storage design](ARCHITECTURE.md#future-storage-and-sync-protocol-design-only).
- [ ] Exercise the interface with local storage and a fault-injecting test backend before choosing a network provider.
- [ ] Demonstrate byte-exact restore in both layouts, retention of the last good version on interruption or permission loss, and rejection of stale writes. Preserve offline operation.

## Open work across milestones

1. Verify signed installation, rotation, rollback behavior and full transfer matrix on physical Android, Windows and Linux machines. Verify device invalidation, storage revocation, provider failure, accessibility and native translations.
2. Add provider generation conflict detection, quota checks, recovery and clearing orphaned encrypted records safely. Add vault-level rename and migration workflows with verified reopen before retirement. Improve large-list performance and full fault injection.
3. Evaluate AndroidX biometric compatibility, supplementary verification and Windows Hello with a non-exportable authentication-bound key. Evaluate Linux TPM policies before enabling device unlock there. Add desktop OS suspend and lock notifications.
4. Review mobile memory limits, decoder-specific downsampling and bounded HEIF via platform APIs. Plan authenticated ranges for PDF and streaming.
5. Obtain independent cryptographic, dependency and licensing review before production use. Defer update activation, sync, mounting and Apple ports.

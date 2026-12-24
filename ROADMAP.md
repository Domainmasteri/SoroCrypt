# Roadmap

## 0.3.1-alpha · local tests

See [platform evidence](docs/PLATFORM_SUPPORT.md) and [manual tests](docs/TESTAUSOHJE.md). The two graphical clients now support internal batch transfers, scoped search, image viewing, portable credentials, separate rotated copies and authenticated local deletion. Android has a local registry, external generation copies and a password-only quick unlock adapter. Keep synthetic originals. The 0.2 fixture remains a required compatibility check.

Both graphical clients support offline PDF reading (16 MiB), UTF-8 editing (1 MiB), vault rename and verified location changes. Desktop switches to a verified copy. Android keeps its private working vault and changes the destination for external generations. The last recorded external generation is checked before autosave. Both workflows retain originals.

## 0.4.0-alpha · storage experiments

- [x] Define a shared Rust storage interface for sealed reads, create-only object writes, capability discovery and conditional head publication. See [storage experiment](ARCHITECTURE.md#sealed-replica-experiment).
- [x] Exercise local and fault-injecting backends with byte-exact restores in both layouts, interrupted transfers, quota failures, permission loss and stale writes.
- [ ] Select the first network provider and validate conditional writes, retries and divergent revisions with synthetic objects. Preserve offline operation. No network backend ships in the clients yet.

## Open work across milestones

1. Verify signed installation, rotation, rollback behavior and full transfer matrix on physical Android, Windows and Linux machines. Verify device invalidation, storage revocation, provider failure, accessibility and native translations.
2. Detect competing sibling generations and add conflict resolution, quota checks, recovery and clearing orphaned encrypted records safely. Improve large-list performance and full fault injection.
3. Evaluate AndroidX biometric compatibility, supplementary verification and Windows Hello with a non-exportable authentication-bound key. Evaluate Linux TPM policies before enabling device unlock there. Add desktop OS suspend and lock notifications.
4. Review mobile memory limits, decoder-specific downsampling and bounded HEIF via platform APIs. Plan authenticated ranges for larger PDFs and streaming.
5. Obtain independent cryptographic, dependency and licensing review before production use. Defer update activation, sync, mounting and Apple ports.

# Roadmap

## 0.3.0-alpha · local tests

See [platform evidence](docs/PLATFORM_SUPPORT.md) and [manual tests](docs/TESTAUSOHJE.md). The two graphical clients now support internal batch transfers, scoped search, image viewing, portable credentials, separate rotated copies and authenticated local deletion. Android has a local registry, external generation copies and a password-only quick unlock adapter. Keep synthetic originals. The 0.2 fixture remains a required compatibility check.

## Next milestones

1. Verify signed installation, rotation, rollback behavior and full transfer matrix on physical Android, Windows and Linux machines. Verify device invalidation, storage revocation, provider failure, accessibility and native translations.
2. Add provider generation conflict detection, quota checks, recovery and clearing orphaned encrypted records safely. Add vault-level rename and migration workflows with verified reopen before retirement. Improve large-list performance and full fault injection.
3. Evaluate AndroidX biometric compatibility, supplementary verification and Windows Hello with a non-exportable authentication-bound key. Evaluate Linux TPM policies before enabling device unlock there. Add desktop OS suspend and lock notifications.
4. Review mobile memory limits, decoder-specific downsampling and bounded HEIF via platform APIs. Plan authenticated ranges for PDF and streaming.
5. Obtain independent cryptographic, dependency and licensing review before production use. Defer update activation, sync, mounting and Apple ports.

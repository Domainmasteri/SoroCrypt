# Contributing to SoroCrypt

Language feedback, accessibility reviews, documentation, test cases and code are welcome. Read [Security](SECURITY.md) before reporting faults. Use synthetic examples only. Public issue templates cover translation, bugs and proposals. For a first change, pick one language or one reproducible issue. Describe the expected behavior and link the relevant screen or command.

## Translate without Rust or Node

1. Edit a file in [locales](locales) on a branch or copy en.json to a new lowercase two- or three-letter language code, for example fr.json. Set name to the language's own name. CLI, desktop and Android discover files automatically on rebuild.
2. Translate values, keeping the English keys exactly once. Use ordinary UTF-8 text. No markup, control characters, empty strings or interpolation. Commands, paths and storage arguments stay unchanged. Distinguish opening a vault from exporting unencrypted data. Preserve password requirements and the development warning.
3. Run `python3 scripts/locales.py` and `python3 tests/locales.py`. A translation-only change needs no cryptographic fixtures. Submit a pull request naming the language and any wording that needs native review.
4. When possible, check the desktop language picker, long text at 200% zoom, keyboard navigation, both themes, empty search and error messages. Try `sorocrypt --lang fr --help` with the actual code. The CLI uses LC_ALL, LC_MESSAGES and LANG in order. Unsupported locales fall back to English.

When adding a message, update **all** catalogs together. Keep user strings out of Rust errors, logs and HTML injection. Use textContent for dynamic text. Region-specific packs and right-to-left layout tests are future extensions.

## Code and testing

Fork, create a focused branch, include regression tests and open a small PR. No live credentials. Explain changes to storage, permissions, memory or data loss behavior. For format work add a versioned test-only fixture and migration notes. Ask for review by a second contributor before merging security-sensitive changes.

```sh
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test --workspace --release
cargo test --release -p sorocrypt-core large_tree -- --ignored --nocapture
python3 tests/fixture.py
python3 tests/updates.py
python3 tests/check_sources.py
python3 tests/cli_roundtrip.py  # after scripts/build-server.sh cli
cargo audit
cargo deny check advisories bans sources
cd apps/desktop
npm ci
npm run build
cd src-tauri
cargo fmt
cargo check
cargo clippy --all-targets
cargo audit
cargo deny check advisories bans sources
```

The optional large-tree test needs over 512 MiB of free space. For the independent test install Linux libargon2 and libsodium. Install cargo-audit and cargo-deny with cargo install --locked. Generate locks only when absent or intentionally reviewing updates. See [architecture](ARCHITECTURE.md) for boundaries and [roadmap](ROADMAP.md) for project ideas.

## License

The starting repository has no license. The owner has not granted a general open-source license yet. Public visibility alone does not grant redistribution rights. Before accepting third-party code or translations, settle the project license and contribution terms. Options for the owner include MIT for a short permissive license, Apache-2.0 for permissive terms with explicit patent provisions, or GPL-3.0-or-later for copyleft distribution. Review dependency compatibility before choosing. No license is selected by this document.

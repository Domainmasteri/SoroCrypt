# SoroCrypt

[Suomeksi](README.fi.md) · [Contribute](CONTRIBUTING.md) · [Security](SECURITY.md) · [Roadmap](ROADMAP.md)

**0.3.1-alpha. No independent audit. Use disposable synthetic data only. Keep the originals.**

SoroCrypt is an offline vault tool for local files and folders. A single file and a directory of encrypted objects share one format. Copying that directory to remote storage is up to you. No account, telemetry or network service is required at runtime.

The CLI and Tauri desktop share [the same catalog](locales) in Deutsch, English, Español, Suomi and Svenska. The desktop follows the system theme and offers light and dark overrides. Vault paths are saved only with opt-in. Disable history to remove recent and favorite paths. Choose a vault path, a storage layout and a long unique passphrase. The minimum is 12 characters. No password reset is available.

## Documents on Android and desktop

Tap a document on Android or double-click it on desktop. Read PDFs up to 16 MiB offline. Edit UTF-8 TXT, MD, LOG and CSV files up to 1 MiB and save directly to the open vault. Save before locking. Locking discards drafts. Use trusted synthetic documents only.

## Server builds

Run `bash scripts/install-server.sh --check` and `bash scripts/fetch-server.sh` on Ubuntu 24.04 x86-64. The server scripts use project-local caches under .cache. Use `bash scripts/build-server.sh MODE` with check, cli, desktop, android-debug, android-release, windows or all. The all mode runs sequentially and excludes release signing. Only trusted builds should have access to signing material. Run `bash scripts/install-server.sh --audit-tools` separately to install cargo-audit and cargo-deny. GitHub Actions remains disabled.

See [Android build instructions](apps/android/README.md), [OnePlus test guide](docs/TESTAUSOHJE.md) and [inactive update design](docs/UPDATES.md). On Windows run scripts/build-windows.ps1 from an x64 Visual Studio Developer PowerShell with C++ tools, Windows SDK, WebView2, Python, Node and stable Rust MSVC. Linux cross-builds need cargo-xwin, a configured MSVC target and NSIS. Check tool licensing before installing. Successful builds go to artifacts/0.3.1-alpha with SHA256SUMS. Check BUILD-REPORT.md and TEST-REPORT.md for actual evidence.

## Build and try

Use stable Rust 1.89 or newer (prefer current stable), a native linker and a terminal. The first build requires registry access. From a new checkout with an unused working directory for the examples, run the following in a POSIX shell.

```sh
cargo test --workspace --release
cargo build --release -p sorocrypt
sc="$PWD/target/release/sorocrypt"
mkdir demo && cd demo
mkdir -p sample/nested/empty
printf 'test\n' > sample/nested/example.txt
"$sc" create local.soro
"$sc" import local.soro sample
"$sc" list local.soro
"$sc" convert local.soro objects.soro chunked
"$sc" convert objects.soro restored.soro single
cmp local.soro restored.soro
"$sc" change-password restored.soro
"$sc" verify restored.soro
"$sc" export restored.soro output
diff -r sample output/sample
```

Each invocation reopens the vault and prompts on the terminal. Use `--lang es` before the command to override the locale. The CLI lists byte counts and paths. Use a new destination for export or conversion. Import adds each selected file or tree under its original base name. Duplicate paths are rejected. Listing authenticates the directory only. Run verify to read every referenced block.

For desktop install [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/), Node 22, npm and Python 3 (available as python3). Then run the following from the repository root.

```sh
cd apps/desktop
npm ci
npm start
 # For local packaging
npm run desktop
```

Use absolute paths in the desktop app. Choose File for a single vault or Folder for a chunked vault. Enter a new path for export, even when using the save dialog. An unlocked session expires after five minutes without input. Locking invalidates the session and requests cooperative cancellation. A write already published stays committed. Use Ctrl+L to lock, Ctrl+A to select visible entries, Ctrl+F to search, F2 to rename and Delete to request removal. Previews are optional and memory-only.

Read [architecture](ARCHITECTURE.md), [format](FORMAT.md), [cryptography](CRYPTOGRAPHY.md) and [threat model](THREAT_MODEL.md) before experimenting. Project licensing is pending the owner's selection. See [license options](CONTRIBUTING.md#license).

## Alpha 3 field testing

See [platform evidence](docs/PLATFORM_SUPPORT.md) and [transfer checklist](docs/TESTAUSOHJE.md). New graphical vaults use experimental SORO0002. Choose password, a random 32-byte key file, both together, or either independently. For OR, supply just one at login. Selecting the key button again clears the selection. Store key backups separately. For new credentials create a separate rotated copy and test it before retiring old copies. The CLI still creates v1 and can access password routes only.

Search includes subfolders by default. Choose a narrower scope or the entire vault. Use Ctrl+C, Ctrl+X and Ctrl+V for internal copies and moves. Select previews per vault and double-click an image. Use arrows to navigate and the mouse wheel to zoom. Desktop previews and saved paths use local settings. Android writes external encrypted snapshots into new directories, leaving earlier versions in place.

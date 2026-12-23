# SoroCrypt

[Suomeksi](README.fi.md) · [Contribute](CONTRIBUTING.md) · [Security](SECURITY.md) · [Roadmap](ROADMAP.md)

**0.1.0-alpha development source. Unverified Rust build, no independent audit. Use disposable synthetic data only. Keep the originals.**

SoroCrypt is an offline vault tool for local files and folders. A single file and a directory of encrypted objects share one format. Copying that directory to remote storage is up to you. No account, telemetry or network service is required at runtime.

The CLI and Tauri desktop share [the same catalog](locales) in Deutsch, English, Español, Suomi and Svenska. The desktop follows the system theme and offers light and dark overrides. It remembers only language and theme. Choose a vault path, a storage layout and a long unique passphrase. The minimum is 12 characters. No password reset is available.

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

Each invocation reopens the vault and prompts on the terminal. Use `--lang es` before the command to override the locale. The CLI lists byte counts and paths. Use a new destination for export or conversion. Import adds the selected file or entire tree under its original base name. Duplicate paths are rejected. Listing authenticates the directory only. Run verify to read every referenced block.

For desktop install [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/), Node 22, npm and Python 3 (available as python3). Then run the following from the repository root.

```sh
cd apps/desktop
npm install
npm start
# For an unpackaged build
npm run desktop
```

Use absolute paths in the desktop app. Choose File for a single vault or Folder for a chunked vault. Enter a new path for export, even when using the save dialog. Listing shows decrypted paths until cleared or after three minutes of input inactivity. Clearing the view does not cancel a running operation.

Read [architecture](ARCHITECTURE.md), [format](FORMAT.md), [cryptography](CRYPTOGRAPHY.md) and [threat model](THREAT_MODEL.md) before experimenting. Project licensing is pending the owner's selection. See [license options](CONTRIBUTING.md#license).

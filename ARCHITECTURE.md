# Architecture

The root workspace builds the CLI and core. Desktop is a separate Cargo root so command-line builds need no webview. Both call the same Rust functions. No networking, filesystem mounts or privileged services are required.

| Component | Responsibility |
|---|---|
| crates/core/src/crypto.rs | Random generation, key derivation, record authentication and wrapping |
| crates/core/src/format.rs | Portable path rules, block sizing, authenticated context |
| crates/core/src/storage.rs | Local sequential reader and staged writer for both layouts |
| crates/core/src/lib.rs | Operation lifetime, import, export, verified copies and password changes |
| crates/cli | Locale detection, hidden terminal input, exit status |
| apps/desktop | Tauri commands calling the core in a blocking worker, TypeScript DOM views |
| locales | Shared build-time JSON, no remote translation requests |

Each CLI call unlocks independently. Desktop and Android use one in-memory Engine per process. The Rust session retains keys, authenticated header, encrypted manifest and decoded entries. A random opaque session ID authorizes commands. A mutex serializes operations and epoch checks suppress stale replies. The inactivity watchdog invalidates sessions after five minutes. Each operation compares the stored prefix with the on-disk snapshot and writers hold a sibling lock through publication. The GUI receives path, size and directory flags for listing. It does not receive master keys. Native dialogs supply paths. A single authenticated traversal feeds export, conversion and verification. Memory scales with directory metadata and a constant number of blocks. The serialized manifest is capped at 32 MiB. Building a new tree can use more memory before serialization.

## Writes and recovery

Cooperating writers take an exclusive sibling .lock file using the OS file lock. The empty file can remain after exit. Readers see immutable blocks and an opened index. New chunk objects use create-new names. The writer flushes records and authenticates a temporary index against its objects before publishing. The single-file writer spools encrypted blocks, assembles and authenticates a temporary file beside the target, then persists it. Keep room for two additional full single-file copies. Conversion verifies the staged bytes before publication. Renames and moves use fresh IDs, nonces and path-bound ciphertext. Deletions update the authenticated index. Obsolete encrypted objects may remain in chunked storage. Never remove the only source.

Atomicity and directory durability depend on the filesystem. Interruption can leave unreferenced objects, lock files or temporary ciphertext. Failure after publication can still mean the new snapshot exists. Preserve all copies, check each with verify and export good snapshots to fresh paths. Retry failed conversions to a new name. Never merge partial objects or delete suspected orphans automatically. Free space is estimated before local writes. Provider quotas, filesystem overhead and concurrent allocations can still cause failure. No repair, resume or guarantee against power loss yet.

## Sealed replica experiment

The separate crates/storage library streams immutable objects into a dedicated local directory, checks readback and conditionally replaces the head under a cooperative lock. Revision digests detect byte changes. The caller must authenticate the manifest and select the required blocks through the core. Keep these replica directories separate from writable client vaults. Failure can leave orphan objects. Clients still use existing local storage.

## Future storage and sync protocol (design only)

Separate object reads, conditional creates, immutable uploads and conditional head updates. Record backend capabilities for byte ranges, version tokens and consistency. For WebDAV, S3 and SFTP, require tested concurrency semantics before enabling writes. Transfer opaque blocks first, authenticate them, then conditionally publish an encrypted generation with parent IDs. Journal successful uploads for resume. When heads diverge, preserve both revisions and ask the user to resolve. Track deletions as tombstones until every participating device has acknowledged them. Keep backup retention independent of sync deletions. A trusted external head or per-device checkpoint is needed for rollback detection.

## Platforms and extensions

Linux, Windows and macOS builds need platform tests including case folding, Unicode normalization, path length, replacement semantics, permissions and reparse points. FAT32 single files must fit below 4 GiB. Prefer chunked storage there. No filesystem size detection yet. File timestamps, ACLs, hard links and extended attributes are outside v1.

The Android module uses crates/mobile with UniFFI. Sequential provider callbacks transfer individual blocks. Future descriptor-backed readers must test seekability and fall back to the local encrypted snapshot when replacement is unsafe. Platform key stores must protect optional unlock credentials. Separate FUSE and native BitLocker, LUKS2 and FileVault adapters from the vault format. Use disposable disk images only. Sharing should re-encrypt selected entries with an independent package key wrapped per recipient. Never distribute a vault master.

## Permanent portability requirements

SoroCrypt is a cross-platform suite. Implement every format feature in the shared Rust core. Vaults and binary key files must travel unchanged across supported systems. Keep old readers and require compatibility tests before adopting a new format. Never remove originals during conversion. Extend all applicable active UIs together and put every new label in every supported catalog. Local device conveniences must preserve portability. Record build and test evidence per platform in [PLATFORM_SUPPORT](docs/PLATFORM_SUPPORT.md). A feature demonstrated on only one platform is not generally complete.

## Alpha 3 operations

The manifest is the source for scoped client-side name search. Batch operations resolve top-level selections first, reserve destinations case-insensitively and publish a single validated index. Internal copies reread authenticated blocks into bounded buffers. The preview path authenticates a limited byte range in the session, then releases the session mutex before decoding. A separate single decoder slot and cancellation generation guard results. PDF viewing currently reads an authenticated document up to 16 MiB into memory for Android PdfRenderer or bundled desktop PDF.js. Future large-document and media readers should expose authenticated bounded ranges and explicit cancellation, with platform-specific rendering kept outside storage. HEIF requires independent decoder limits and metadata handling per OS and is currently disabled.

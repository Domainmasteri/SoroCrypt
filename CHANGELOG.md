# Changelog

## 0.3.1-alpha — local testing only

* Added offline PDF reading and revision-checked text editing on desktop and Android in all five languages.
* Added vault rename, verified location changes and Android checks for changes to the last external copy.
* Started the 0.4 storage interface with local and fault-injection tests.

## 0.3.0-alpha — local testing only

* Added transactional multi-selection transfers, scoped recursive search and multi-block image viewing.
* Added versioned Android exports, device-local registry controls and explicit vault deletion.
* Added experimental SORO0002 with portable binary keys, four unlock methods and separate credential rotation copies.
* Added an Android hardware-backed quick-unlock adapter for password-only vaults. Hardware verification remains pending.

## 0.2.0-alpha — unreleased

* Added a Rust session with idle expiry, stale snapshot detection, cooperative cancellation, read-only mode and progress reporting.
* Added selective exports, multi-source imports into subdirectories, folder creation, path-bound re-encryption for moves and renames, and confirmed deletion.
* Replaced the desktop operation forms with a five-language browser, optional in-memory previews, breadcrumbs, keyboard controls and opt-in history.
* Added the Android Compose client with UniFFI, Storage Access Framework callbacks and encrypted local snapshots.
* Added server-only package builds, lockfiles, cross-client tests, a OnePlus checklist and an offline model for future update eligibility.

## 0.1.0-alpha — unreleased

* Added the v1 draft, local storage engine and CLI source.
* Connected a multilingual Tauri desktop source tree to the same core.
* Added German, Finnish, Spanish, Swedish and English catalogs, contributor checks, an independent fixture and local server build scripts.

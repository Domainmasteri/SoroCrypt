# Roadmap

## 0.3.0-alpha · local test build

Both graphical clients use the v1 Rust core. They support creating, opening, importing, browsing, locking, verifying, copying between layouts, exporting selections and changing passwords. Desktop adds path edits, keyboard shortcuts and optional history. Android uses private encrypted copies and explicit copy-out through the system picker. Preserve the source and verify the exported copy before changing devices. All five catalogs are shared.

The Rust workspace, terminal workflow, Linux JVM bridge and catalog tests have run with synthetic inputs. Read the local BUILD-REPORT.md and TEST-REPORT.md in artifacts/0.3.0-alpha for package results. Generated packages stay out of Git. The [manual checklist](docs/TESTAUSOHJE.md) still requires a graphical desktop and phone.

## Next milestones in order

1. Complete Windows packaging, phone and desktop acceptance, and the two-way vault transfer. Verify installer identity and dependency advisories. Exercise accessibility and each translation with native speakers.
2. Test interruption, quota exhaustion, deep trees, hostile filesystem changes and recovery into new destinations. Measure peak memory and latency on representative devices. Review metadata limits, cancellation in provider copies and atomic publication.
3. Integrate desktop OS lock events, improve mobile edit parity, progress and preview handling, and test background transitions. Design safe conversion resume, compaction and cleanup.
4. Review the format, key lifecycle and recovery design independently before supporting sensitive data. Test restoration, signed releases and signed update verification before enabling any update service.
5. Explore storage backends, conflict-safe sync, versioning, encrypted sharing and independent backups. Defer native mounts, disk work in isolated images, iOS and macOS.

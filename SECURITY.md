# Security policy

No version is approved for real secrets or irreplaceable files. There has been no independent security audit. Keep originals and test only in private directories with disposable data.

Use GitHub's private vulnerability reporting **if enabled** under the repository Security tab. If unavailable, request a private contact from the maintainer without disclosing details publicly. Include the commit, OS, synthetic reproduction and impact privately. Do not send passwords, keys, real paths, vaults, terminal transcripts containing names or user data.

A release needs independent review, reproducible dependency locks, advisory and license checks, crash and low-disk testing, recovery drills and cross-platform compatibility results. Review [known threats](THREAT_MODEL.md) and [key lifecycle](CRYPTOGRAPHY.md).

All 0.3 key slots and platform unlock adapters are experimental. Do not rely on physical erasure, revocation of previous snapshots or device authentication on another machine. Use only disposable data. Verify recovery with the normal method after every transfer and before uninstalling. A debug APK can be inspected with debugging tools. Release packaging does not imply review.

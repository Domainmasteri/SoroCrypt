# SoroCrypt v1 draft

All integers are unsigned little-endian. Strings are UTF-8 without normalization. A sealed record consists of a 24-byte random nonce, ciphertext of plaintext length, then a 16-byte Poly1305 tag. Associated data (AAD) is supplied separately.

| Offset | Bytes | Value |
|---|---:|---|
| 0 | 8 | ASCII SORO0001 |
| 8 | 16 | random vault ID |
| 24 | 12 | three u32 values 65536, 3, 4 (KiB, passes, lanes) |
| 36 | 16 | random Argon2id salt |
| 52 | 72 | sealed master key with bytes 0..51 as AAD |
| 124 | 4 | N, sealed manifest length including nonce and tag, 40 through 33554432 |
| 128 | N | sealed JSON array with vault ID as AAD |

Reject any other magic or KDF tuple before allocating KDF memory. The length field is bounded before allocation and must frame an authentic record. A single file appends sealed blocks in manifest order without padding or trailing data. A chunked directory stores exactly the prefix through the manifest in `index`, and one sealed record per object named by block ID. Verification ignores unreferenced objects. Neither layout has a trusted generation counter.

Each entry has exactly four fields. Example for an empty file:

```json
{"path":"empty.txt","directory":false,"size":0,"blocks":[]}
```

Paths use forward slashes, parents first. Directories have zero size. Names cannot include control characters, Windows device names, reserved punctuation, trailing spaces or dots. Limits are 255 bytes per component, 128 components and 4096 bytes per path. Reject lowercase path collisions. Empty files have zero blocks. Other files use ceil(size / 4194304) blocks, with only the final block possibly short. Each ID is a unique random 128-bit value encoded as 32 lowercase hex characters.

Block AAD concatenates vault ID, u64 total file size, u64 zero-based block index, 32 ASCII ID bytes and path bytes. The authenticated manifest fixes the ordered IDs and expected lengths. Imports only append new paths. Renames and moves re-encrypt all affected blocks with new IDs. Directory entries may move ahead of files to preserve parent ordering. Deletion removes references without invalidating earlier snapshots. There is no mutable file version scheme yet. Whole-snapshot replay remains possible.

[Fixture](tests/v1.hex) is hex-encoded v1 with public password `fixture only`. Run `python3 tests/fixture.py` on Linux with libargon2.so.1 and libsodium.so.23. The independent Python harness uses fixed **test-only** material. It checks the stored fixture and never accepts user vault paths.

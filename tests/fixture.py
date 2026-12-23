"""Independent Linux fixture generator. Public test secrets, never use on real files."""
import ctypes as c
import hashlib
import hmac
import json
from pathlib import Path
import struct
import tempfile
import time

sodium = c.CDLL("libsodium.so.23")
argon = c.CDLL("libargon2.so.1")
assert sodium.sodium_init() >= 0
root = Path(__file__).parent
password = b"fixture only"
identity = bytes(range(16))
master = bytes(range(32))
salt = bytes(range(16, 32))
block_id = "0123456789abcdef" * 2
data = "päivää 🌲".encode()
path = "test/ä.txt"
index = [
    dict(path="test", directory=True, size=0, blocks=[]),
    dict(path=path, directory=False, size=len(data), blocks=[block_id]),
]


def derive(label):
    # RFC 5869 with one output block, solely to cross-check RustCrypto.
    prk = hmac.digest(identity, master, "sha256")
    return hmac.digest(prk, label + b"\x01", "sha256")


def wrap_key(secret):
    out = c.create_string_buffer(32)
    assert argon.argon2id_hash_raw(3, 65536, 4, secret, c.c_size_t(len(secret)),
                                  salt, c.c_size_t(16), out, c.c_size_t(32)) == 0
    return out.raw


def seal(key, aad, msg, number):
    nonce = bytes([number]) * 24  # deterministic fixture only
    out = c.create_string_buffer(len(msg) + 16)
    assert sodium.crypto_aead_xchacha20poly1305_ietf_encrypt(
        out, None, msg, c.c_ulonglong(len(msg)), aad, c.c_ulonglong(len(aad)),
        None, nonce, key) == 0
    return nonce + out.raw


def read(key, aad, blob):
    out = c.create_string_buffer(len(blob) - 40)
    rc = sodium.crypto_aead_xchacha20poly1305_ietf_decrypt(
        out, None, None, blob[24:], c.c_ulonglong(len(blob)-24),
        aad, c.c_ulonglong(len(aad)), blob[:24], key)
    if rc:
        raise ValueError("authentication")
    return out.raw


def reject(key, aad, blob):
    try:
        read(key, aad, blob)
    except ValueError:
        return
    raise AssertionError("unexpected authentication")


start = time.monotonic()
key = wrap_key(password)
print("Argon2id, ms:", round(1000 * (time.monotonic()-start)))
prefix = b"SORO0001" + identity + struct.pack("<III", 65536, 3, 4) + salt
header = prefix + seal(key, prefix, master, 1)
manifest = seal(derive(b"directory"), identity, json.dumps(index, ensure_ascii=False).encode(), 2)
aad = identity + struct.pack("<QQ", len(data), 0) + block_id.encode() + path.encode()
block = seal(derive(b"content"), aad, data, 3)
single = header + struct.pack("<I", len(manifest)) + manifest + block
assert len(header) == 124
assert read(key, prefix, header[52:]) == master
reject(wrap_key(b"wrong"), prefix, header[52:])
assert json.loads(read(derive(b"directory"), identity, manifest)) == index
reject(derive(b"directory"), identity[::-1], manifest)
reject(derive(b"content"), aad + b"x", block)
reject(derive(b"content"), aad, block[:-1] + bytes([block[-1] ^ 1]))
with tempfile.TemporaryDirectory() as tmp:
    directory = Path(tmp)
    (directory / "index").write_bytes(single[:-len(block)])
    (directory / block_id).write_bytes(block)
    rebuilt = (directory / "index").read_bytes() + (directory / block_id).read_bytes()
    assert rebuilt == single
    assert read(derive(b"content"), aad, rebuilt[-len(block):]) == data
fixture = root / "v1.hex"
if fixture.exists():
    assert bytes.fromhex(fixture.read_text()) == single
else:
    fixture.write_text(single.hex() + "\n")
print("v1 fixture SHA-256", hashlib.sha256(single).hexdigest())

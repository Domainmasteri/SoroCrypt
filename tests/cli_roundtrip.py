"""POSIX acceptance test. Only disposable data and public fixture passphrases."""
import errno
import os
from pathlib import Path
import pty
import select
import tempfile
import time

root = Path(__file__).resolve().parents[1]
binary = root / "artifacts/0.2.0-alpha/sorocrypt"
old, new = b"fixture only", b"fixture changed"


def run(*args, answers=(old,), expected=0):
    pid, fd = pty.fork()
    if pid == 0:
        os.execv(binary, [str(binary), "--lang", "en", *args])
    received = bytearray()
    sent = 0
    deadline = time.monotonic() + 120
    try:
        while True:
            if time.monotonic() > deadline:
                os.kill(pid, 9)
                raise TimeoutError(args[0])
            if not select.select([fd], [], [], 1)[0]:
                continue
            try:
                block = os.read(fd, 4096)
            except OSError as exc:
                if exc.errno == errno.EIO:
                    break
                raise
            if not block:
                break
            received.extend(block)
            if sent < len(answers) and received.endswith(b": "):
                # rpassword may print the prompt just before disabling echo.
                time.sleep(0.1)
                os.write(fd, answers[sent] + b"\n")
                sent += 1
    finally:
        os.close(fd)
        _, code = os.waitpid(pid, 0)
    assert os.waitstatus_to_exitcode(code) == expected, args[0]
    assert sent == len(answers) and all(secret not in received for secret in answers)
    return bytes(received)


with tempfile.TemporaryDirectory() as test:
    os.chdir(test)
    Path("sample/nested/empty").mkdir(parents=True)
    data = bytes(range(256)) * 16400
    Path("sample/nested/ä.bin").write_bytes(data)
    run("create", "local.soro", answers=(old, old))
    run("import", "local.soro", "sample")
    assert "sample/nested/ä.bin".encode() in run("list", "local.soro")
    run("convert", "local.soro", "blocks", "chunked")
    run("convert", "blocks", "back.soro", "single")
    assert Path("local.soro").read_bytes() == Path("back.soro").read_bytes()
    run("change-password", "back.soro", answers=(old, new, new))
    run("verify", "back.soro", expected=1)
    run("verify", "back.soro", answers=(new,))
    run("export", "back.soro", "out", answers=(new,))
    assert Path("out/sample/nested/ä.bin").read_bytes() == data
    assert Path("out/sample/nested/empty").is_dir()
print("CLI acceptance test passed")

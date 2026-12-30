"""Black-box test for the native byte stream, independent of Rust read sizes."""
import os
from pathlib import Path
from select import select
from subprocess import PIPE, Popen, run
from time import monotonic

ROOT = Path(__file__).resolve().parents[1]
COMMAND = ["target/release/ontog-kind", "flow", "examples", "echo.ontog"]
TIMEOUT = 10


def check_exit(status, stderr):
    if status or stderr:
        raise AssertionError(f"exit {status}, stderr {stderr[:512]!r}")


def batch(name, data):
    result = run(COMMAND, cwd=ROOT, input=data, capture_output=True, timeout=TIMEOUT)
    check_exit(result.returncode, result.stderr)
    if result.stdout != data:
        raise AssertionError(f"{name} changed {len(data)} bytes to {len(result.stdout)}")
    print(f"ok  {name}  {len(data)} bytes")


def round_trip(child, data, deadline):
    # Wait for the exact response before writing more. No newline or EOF is
    # required to make the first bytes visible. A pipe read can be partial.
    child.stdin.write(data)
    child.stdin.flush()
    received = bytearray()
    while len(received) < len(data):
        left = deadline - monotonic()
        if left <= 0 or not select([child.stdout], [], [], left)[0]:
            raise TimeoutError("echo stalled with stdin still open")
        chunk = os.read(child.stdout.fileno(), len(data) - len(received))
        if not chunk:
            raise AssertionError("premature EOF with stdin still open")
        received.extend(chunk)
    if received != data:
        raise AssertionError(f"interactive bytes differ near {received[:32]!r}")


def interactive():
    with Popen(COMMAND, cwd=ROOT, stdin=PIPE, stdout=PIPE, stderr=PIPE) as child:
        try:
            deadline = monotonic() + TIMEOUT
            # Split both a UTF-8 code point and a CRLF across distinct requests.
            for part in (b"one\0\xe4", b"\xba\x8c\r", b"\nthree\xff"):
                round_trip(child, part, deadline)
            # Neither peer needs to buffer the full unterminated record.
            block = bytes(range(256)).replace(b"\n", b"\xff") * 16
            for index in range(4096):
                # Distinct prefixes detect replay of an earlier read.
                round_trip(child, b"%04x" % index + block[4:], deadline)
            # communicate closes stdin and captures any extra output at EOF.
            tail, errors = child.communicate(timeout=TIMEOUT)
            check_exit(child.returncode, errors)
            if tail:
                raise AssertionError(f"unexpected output at EOF {tail[:32]!r}")
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
    print("ok  interactive split UTF-8, split CRLF and 16 MiB without LF before EOF")


if __name__ == "__main__":
    batch("empty", b"")
    batch("line endings, NUL, incomplete UTF-8", b"\r\nA\0B\n\r\xe4\xba")
    batch("all octets, unaligned final byte", bytes(range(256)) * 1024 + b"!")
    interactive()

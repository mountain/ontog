"""Linux probe. Check every echoed byte, sampling the same child's VmHWM."""
from pathlib import Path
import sys
from subprocess import PIPE, Popen
from time import monotonic
from echo_cli import ROOT, round_trip, check_exit

def measure(program, binary):
    block = bytes(range(256)) * 16
    args = [binary, "flow", "examples", program]
    with Popen(args, cwd=ROOT, stdin=PIPE, stdout=PIPE, stderr=PIPE) as p:
        try:
            deadline = monotonic() + 60
            for i in range(1, 64 * 256 + 1):
                round_trip(p, i.to_bytes(4, "little") + block[4:], deadline)
                if i in (256, 4096, 16384):
                    status = Path(f"/proc/{p.pid}/status").read_text()
                    hwm = next(line.split()[1] for line in status.splitlines() if line.startswith("VmHWM:"))
                    print(program, i // 256, hwm, sep="\t")
            tail, err = p.communicate(timeout=10)
            check_exit(p.returncode, err)
            if tail:
                raise AssertionError("extra data after EOF")
        finally:
            if p.poll() is None:
                p.kill()
                p.wait()

if __name__ == "__main__":
    if len(sys.argv) > 2:
        raise SystemExit("usage: python3 tests/stream_memory.py [BINARY]")
    binary = Path(sys.argv[1]).resolve(strict=True) if len(sys.argv) == 2 else ROOT / "target/release/ontog-kind"
    print("program", "MiB_checked", "child_VmHWM_KiB", sep="\t")
    for item in ["echo.ontog", "relay.ontog"]:
        measure(item, binary)

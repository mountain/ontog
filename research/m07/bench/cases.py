"""Replay small databases, including the M0.3 scope and type controls."""
import json
from pathlib import Path
import re
import subprocess
import tempfile


def verdict(path, case):
    path.write_text(case["database"])
    p = subprocess.run(["target/release/examples/stream", "target/deployment", path],
                       capture_output=True, text=True, timeout=20)
    if p.returncode and (p.returncode != 1 or "InvalidData" not in p.stderr):
        raise ValueError((case["case"], p.stderr))
    return p.returncode == 0, p.stderr


def check():
    cases = json.loads(Path("../m06/reports/oracle.json").read_text())["runs"]
    scope = json.loads(Path("../m03/reports/oracle.json").read_text())
    ok = errors = positions = 0
    with tempfile.TemporaryDirectory() as root:
        mm = Path(root)/"input.mm"
        for case in cases:
            valid, message = verdict(mm, case)
            if valid != (case["proof_scaffold"] == "ok"):
                raise ValueError((case["case"], case["form"], case["proof_scaffold"], message))
            if valid:
                ok += 1
            else:
                errors += 1
            if "first_difference" in case:
                match = re.search(r"at token (\d+)", message)
                if not match or int(match[1]) != case["first_difference"][0]:
                    raise ValueError((case["case"], case["form"], message, case["first_difference"]))
                positions += 1
        exceptions = []
        for case in scope["probes"] + scope["differentials"]:
            valid, message = verdict(mm, case)
            if valid != case["m03_valid"]:
                raise ValueError((case["case"], message))
            if valid != (case["proof_scaffold"] == "ok"):
                exceptions.append(case["case"])
    if exceptions != ["retyped-variable"]:
        raise ValueError(("unexpected differences", exceptions))
    if (ok, errors, positions) != (120, 99, 30):
        raise ValueError("missing cases")
    print(f"{ok} valid and {errors} invalid M0.6 cases agree with ProofScaffold, "
          f"{positions} mismatch positions agree.")
    print("All 33 M0.3 outcomes preserved. Known reference difference: retyped-variable.")


if __name__ == "__main__":
    check()

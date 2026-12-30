"""Replay the schemeta R3, Number World and Wino-Case programs from v0.0.2 modules."""
import argparse
import hashlib
import json
import os
from pathlib import Path
from random import Random
from shutil import copyfile, copytree
import subprocess
from tempfile import TemporaryDirectory

from oracle import audit
from wino_controls import evaluate


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MSE = HERE.parent / "sources/research/mse12"
TARGET = ROOT / "target/catalog/history"


def layout_binary(path):
    if path:
        return path.resolve(strict=True)
    binary = TARGET.parent / "layout"
    binary.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["rustc", "--edition=2021", HERE.parent / "layout.rs",
                    "-o", binary], check=True)
    return binary


def executable(path, package, name):
    if path:
        return path.resolve(strict=True)
    subprocess.run(["cargo", "build", "--release", "--locked", "--manifest-path",
                    package / "Cargo.toml", "--bin", name, "--target-dir", TARGET],
                   check=True)
    return TARGET / "release" / name


def verify(root, name):
    """Check paths as well as content. Checksums are from the split releases."""
    expected = {}
    for line in (HERE / (name + ".sha256")).read_text(encoding="utf-8").splitlines():
        digest, path = line.split("  ", 1)
        if path in expected:
            raise ValueError(f"duplicate path {path}")
        expected[path] = digest
    actual = {p.relative_to(root).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
              for p in root.rglob("*") if p.is_file()}
    if actual != expected:
        changed = sorted(k for k in actual.keys() | expected.keys()
                         if expected.get(k) != actual.get(k))
        raise ValueError(f"{name} differ from the original files: {changed}")
    print(f"{len(expected)} {name} match the original SHA-256 digests.", flush=True)


def stage(layout, dest, check=True):
    dest.mkdir(parents=True, exist_ok=False)
    for name in ("number-world", "wino", "schemeta-r3"):
        subprocess.run([layout, "expand", HERE / name, dest / name], check=True)
    if check:
        verify(dest, "sources")
    # R3 originally found its arithmetic dictionary in a sibling engine checkout.
    r3 = dest / "r3"
    subprocess.run([layout, "expand", HERE.parent / "demos/data/geometry/math",
                    r3 / "data"], check=True)
    (r3 / "mounts.schemeta").write_text(
        "{namespace:space}｜{directory:root}\n\nr3\ndata\n", encoding="utf-8")
    for src in (dest / "schemeta-r3").iterdir():
        copyfile(src, r3 / "data" / src.name)
    # The original case is an overlay on the MSE host's library deployment.
    # Only the common packages and imports are needed. No MSE questions or answers.
    scene = dest / "scene"
    subprocess.run([layout, "expand", MSE / "packages", scene / "packages"], check=True)
    copyfile(MSE / "mounts.schemeta", scene / "mounts.schemeta")
    for src, folder in [("lesson", "questions"), ("reasons", "queries")]:
        path = Path("examples") / folder / "data"
        copytree(dest / "wino" / src, scene / path)
        copyfile(MSE / path / "imports.schemeta", scene / path / "imports.schemeta")


def check_r3(binary, home):
    references = json.loads((HERE / "r3-reference.json").read_text(encoding="utf-8"))
    for entry in references:
        name, seed, *given = entry["query"]
        size, index = entry["choice"]
        if size != 2 or Random(int(seed)).randrange(size) != index:
            raise ValueError(f"wrong archived choice for {name} seed {seed}")
        actual = subprocess.check_output(
            [binary, "run", "r3", Path(name).stem, seed, *given],
            env={**os.environ, "ONTOG_ROOT": str(home)}, encoding="utf-8",
            timeout=30).splitlines()
        expected = entry["output"].copy()
        if name == "east.issue":
            # R3 printed one identity per paragraph. WD1 prints the group identity once.
            editions = expected[0].removeprefix("edition = ").split("｜")
            if len(set(editions)) != 1 or any(len(row.split("｜")) != len(editions)
                                               for row in expected[1:]):
                raise ValueError("inconsistent archived edition")
            expected[0] = "edition = " + editions[0]
        if actual != expected:
            raise ValueError((entry["query"], expected, actual))
    print(f"R3: {len(references)} comparisons, including a conflict without resampling.",
          flush=True)


def check_numbers(binary, home, outputs):
    def invoke(*args):
        return subprocess.check_output([binary, *args], cwd=home, timeout=120)

    world = outputs / "world"
    (outputs / "build.json").write_bytes(invoke("build", "360", world))
    expected = audit(world, 360)
    (outputs / "oracle.json").write_bytes((json.dumps(expected, indent=2) + "\n").encode())
    for name, zh, en, answer in [
        ("divisors", "360的所有约数", "All divisors of 360", expected["divisors"]["values"]),
        ("greatest", "求100以内最大的质数", "Find the largest prime at most 100",
         expected["greatest_prime"]["value"]),
    ]:
        reply = invoke("ask", "zh", zh)
        (outputs / (name + ".json")).write_bytes(reply)
        if (json.loads(reply)["answer"] != answer or
                json.loads(invoke("ask", "en", en))["answer"] != answer):
            raise ValueError(f"wrong bilingual answer to {en}")
    if (json.loads(invoke("opposite", "-999")) != "999" or
            json.loads(invoke("ask", "zh", "1以内最大的质数"))["answer"] is not None):
        raise ValueError("failed a number-world boundary case")
    print(f"Number World: {len(expected['divisors']['values'])} divisors of 360, "
          f"greatest prime through 100 = {expected['greatest_prime']['value']}, "
          f"{expected['divisibility_rows']} divisibility rows checked.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--layout", type=Path, help="use a prebuilt layout binary")
    parser.add_argument("--wd1", type=Path, help="use a prebuilt ontog-wd1 binary")
    parser.add_argument("--number", type=Path, help="use a prebuilt number-world binary")
    parser.add_argument("--finite", type=Path, help="use a prebuilt ontog-finite binary")
    parser.add_argument("--stage", type=Path, metavar="NEW_DIR",
                        help="expand for manual queries only, without the snapshot checks")
    args = parser.parse_args()
    os.environ.pop("ONTOG_ROOT", None)
    layout = layout_binary(args.layout)
    if args.stage:
        stage(layout, args.stage.resolve(), check=False)
        return
    with TemporaryDirectory() as tmp:
        inputs, outputs = Path(tmp) / "inputs", Path(tmp) / "outputs"
        stage(layout, inputs)
        outputs.mkdir()
        wd1 = executable(args.wd1, ROOT / "wd1", "ontog-wd1")
        check_r3(wd1, inputs / "r3")
        number = executable(args.number, HERE / "number-host", "number-world")
        check_numbers(number, inputs / "number-world", outputs)
        finite = executable(args.finite, ROOT / "research/mse12", "ontog-finite")
        result = evaluate(finite, inputs / "scene")
        (outputs / "wino.json").write_bytes(
            (json.dumps(result, indent=2, ensure_ascii=False) + "\n").encode())
        print(f"Wino-Case: {result['paired']} bilingual pairs, "
              f"{len(result['controls'])} controls, unseen pronoun rejected.")
        verify(outputs, "outputs")


if __name__ == "__main__":
    main()

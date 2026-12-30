"""Browse the ordinary examples relation and invoke an existing, local adapter."""
from dataclasses import dataclass
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory
import argparse
import os
import shlex
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
DEFAULT = ROOT / "target/catalog/project"
LAYOUT = DEFAULT.parent / "layout"


@dataclass(frozen=True)
class Example:
    id: str
    source: str
    host: str
    arguments: str
    en: str
    zh: str


def entries():
    """The index has a fixed schema and one literal line per cell."""
    raw = run([LAYOUT, "read", HERE / "index.ontog", "examples.relation"],
              check=True, capture_output=True).stdout.decode()
    header, *records = raw.rstrip().split("\n\n")
    if header != "{name:id}｜{file:source}｜{name:host}｜{text:arguments}｜{text:en}｜{text:zh}":
        raise ValueError("unexpected example schema")
    result = {}
    for record in records:
        e = Example(*record.splitlines())
        path = (ROOT / e.source).resolve()
        if e.id in result or not (path.is_relative_to(ROOT) and path.is_file()
                                  and path.suffix == ".ontog"):
            raise ValueError(f"invalid example {e}")
        result[e.id] = e
    return result


def invoke(p, e, *, data=None, capture=False, arguments=None):
    """Paths in the examples refer to local build products. No shell evaluation."""
    env = os.environ.copy()
    for k in ["ONTOG_ROOT", "ONTOG_PREFIX"]:
        env.pop(k, None)
    args = shlex.split(e.arguments) if not arguments else arguments
    h = e.host
    cwd = p / "research"
    binary = p / "bin"
    if h in ("text", "geometry", "address", "r3"):
        root = {"text":"text", "geometry":"geometry", "address":"examples"}.get(h)
        cwd = p / "demos/wd1" / root if root else p / "history/r3"
        env["ONTOG_ROOT"] = str(cwd)
        exe = "ontog-wd1"
    elif h == "queue":
        cwd, exe = p / "demos", "ontog-service"
        if args[0] not in ("run", "trace"):
            raise ValueError("queue examples use run or trace")
        binary = p / "target/release"
    elif h == "number":
        cwd, exe = p / "history/number-world", "number-world"
    elif h == "wino":
        cwd, exe = p / "history/scene", "ontog-finite"
    elif h in ("finite", "mse5"):
        cwd, exe = cwd / "mse12", "ontog-finite" if h == "finite" else "mse5"
    elif h in ("ward", "shifts"):
        cwd, exe = cwd / "w1", "ontog-w1" if h == "ward" else "shifts"
    elif h in ("l1", "m01", "m02", "m03", "m04", "m05", "m06", "m07"):
        cwd, exe = cwd / h, h
        args = ["target/deployment"] + ([] if h == "m07" else ["examples"]) + args
    elif h == "kind":
        cwd, exe = cwd / "ontog-kind", "ontog-kind"
        if args[0] == "page":
            _, entry, fields, *values = args
            with TemporaryDirectory() as temp:
                result = run([binary/exe, "examples", "page.ontog", entry, "42", fields,
                              temp, *values], cwd=cwd, env=env, capture_output=True)
                if not result.returncode:
                    result.stdout = b"\n".join((Path(temp)/(field+".txt")).read_bytes()
                                               for field in fields.split(","))
                if not capture:
                    sys.stdout.buffer.write(result.stdout)
                    sys.stderr.buffer.write(result.stderr)
                return result
    else:
        raise ValueError(f"unknown adapter {h}")
    return run([binary/exe, *args], cwd=cwd, env=env, input=data, capture_output=capture)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", default=DEFAULT, type=Path)
    parser.add_argument("action", choices=["list", "source", "run"])
    parser.add_argument("example", nargs="?")
    parser.add_argument("arguments", nargs=argparse.REMAINDER,
                        help="replace the default arguments of this adapter")
    options = parser.parse_args()
    if not LAYOUT.exists():
        parser.error("build target/catalog/layout per catalog/README.md or run sh catalog/check.sh")
    examples = entries()
    if options.action == "list":
        for e in examples.values():
            print(f"{e.id:20} {e.host:9} {e.en} · {e.zh}")
    else:
        if options.example not in examples:
            parser.error("unknown example, see list")
        e = examples[options.example]
        if options.action == "source":
            print((ROOT / e.source).read_text(), end="")
        else:
            if not (options.project / "bin").exists():
                parser.error("run sh catalog/check.sh to build the examples")
            sys.exit(invoke(options.project.resolve(), e, arguments=options.arguments).returncode)

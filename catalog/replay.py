"""Exercise every indexed example, then independently check the staged results."""
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory
import gzip
import hashlib
import json
import os
import sys
import xml.etree.ElementTree as ET
from og import entries, invoke, ROOT, LAYOUT


def require(test, note):
    if not test:
        raise ValueError(note)


def layout_checks(tmp):
    source, dest = tmp / "directory", tmp / "expanded"
    source.mkdir()
    (source / "a.ontog").write_text("k.relation {\n    {text:v}\n\n    #fff\n}\n")
    other = source / "b.ontog"
    for body in ["{missing.ontog}", "{b.ontog}", "{../b.ontog}",
                 "k.relation {\n    {text:v}\n}", "mounts.schemeta {\n    {text:v}\n}"]:
        other.write_text(body)
        p = run([LAYOUT, "expand", source, dest], capture_output=True)
        require(p.returncode and not dest.exists(), f"failed to reject {body}")
    other.write_text("{a.ontog}\n")
    run([LAYOUT, "expand", source, dest], check=True)
    p = run([LAYOUT, "expand", source, dest], capture_output=True)
    require(p.returncode and (dest / "k.relation").read_bytes() == b"{text:v}\n\n#fff\n", "overwrite")
    p = run([LAYOUT, "pack", source, source/"nested/output"], capture_output=True)
    require(p.returncode and not (source/"nested").exists(), "recursive destination")


def examples(p, tmp):
    payload = bytes(range(256))*40
    inputs = {"broadcast": b"hangzhou\n", "echo":payload, "relay":payload,
              "first":b"one\r\ntwo\n", "zero":b"a\0\0b", "lines":b"3\n6\n5\n8\n"}
    actual = {}
    index = entries()
    for name,e in index.items():
        result = invoke(p, e, capture=True, data=inputs.get(name,b""))
        if name == "double":
            require(result.returncode == 1 and not result.stdout and
                    b"present[idle,0] -> publish[publishing,2] -> again[publishing,1] -> present[idle,0]"
                    in result.stderr, "expected a counterexample before publication")
        else:
            require(result.returncode == 0 and result.stdout, (name, result.stderr[:300]))
        actual[name] = result.stdout
    for key, expected in dict(echo=payload, relay=payload, first=b"one\n",
                               lines=b"25\n100\n169\n289\n", zero=b"a||b|").items():
        require(actual[key] == expected, key)
    require("温差14℃" in actual["station"].decode(), "temperature difference")
    require(ET.fromstring(actual["diagram"]).tag.endswith("}svg"), "diagram")
    require(b"<svg" in actual["multimodal"] and b"Triangle" in actual["multimodal"], "page")
    require(json.loads(actual["multiply"])[2] == "56088", "queue")
    ward = [json.loads(line)["relations"]["answers"] for line in actual["ward"].splitlines()]
    require(ward[0] == ward[-1] == [{"answer":"Xiao Li"}] and ward[1] == ward[3]
            and len(ward[1]) == 2 and ward[2] == [{"answer":"Xiao Zhang"}], "defaults")
    shifts = list(map(json.loads, actual["shifts"].splitlines()))
    require(len(shifts) == 11 and shifts[7]["invalidated"] == ["day-2","night-2"] and
            shifts[9]["invalidated"] == ["day-1","day-2","day-3"] and
            sum(v["reused"] for d in shifts[1:] for v in d["scenes"].values()) == 54, "locality")
    require(json.loads(actual["night"])["output"] is True, "W1 export")
    require(len(json.loads(actual["suzhou"])["output"]["rows"]) == 2, "homonyms")
    require([int(r[0]) for r in json.loads(actual["common"])["output"]["rows"]]
            == [1,2,3,4,6,12], "set intersection")
    for key, reason in dict(dv="disjoint-failure", premise="essential-mismatch",
                            scope="inactive-hypothesis").items():
        row = json.loads(actual[key])
        require(row["valid"] is False and row["reason"] == reason, key)
    for key in ["m01","m02","m03","m04","m05"]:
        require(json.loads(actual[key])["valid"] is True, key)
    require(json.loads(actual["m06"])["justification"]["rows"], "intervals")
    require(json.loads(actual["m07"])["theorems"] == 2, "small stream")
    print(f"{len(index)} indexed examples exercised, including expected rejections.")
    return actual


def math_checks(p, tmp, actual):
    home, tools = p / "research/mse12", p / "bin"
    def command(*args):
        return run(args, cwd=home, check=True, capture_output=True).stdout
    run([sys.executable,"-B","spec/conformance/check.py","--adapter",tools/"ontog-wd1"],
        cwd=home, check=True)
    out = tmp / "answers"
    run(["bash","checks/cases.sh",out], check=True, cwd=home)
    golden = home / "reports/answers"
    files = sorted(golden.glob("*.relation"))
    require(len(files) == 17, "answer coverage")
    for f in files:
        require(f.read_bytes() == (out / f.name).read_bytes(), f)
    for f in (home / "reports/fibonacci").glob("*.relation"):
        got = command(tools/"ontog-finite","run",f.stem,"limit=9999")
        require(got == f.read_bytes(), f)
    print("17 finite queries and five four-digit Fibonacci results reproduced.")
    domain = home/"reports/domain"
    chord = tmp/"chord.domain"
    chord.write_bytes(actual["domain"])
    partner = tmp/"partner.progression"
    middle = tmp/"middle.progression"
    for name, args in [
        ("partner", ["project",chord,"partner","points=20"]),
        ("points", ["project",chord,"points","partner=12"]),
        ("middle", ["intersect",partner,"examples/domain/prefer.interval"]),
        ("selected", ["intersect",middle,"examples/domain/every-third.progression"])]:
        (tmp/(name+".progression")).write_bytes(command(tools/"mse5",*args))
    for f in domain.iterdir():
        require((tmp/f.name).read_bytes() == f.read_bytes(), f)
    samples = tmp/"samples.jsonl"
    batch = command(tools/"mse5","bench","0","2")
    cases = [f"{letter}{i}" for letter in "PCLD" for i in range(1,4)]
    samples.write_bytes(batch + b"".join(actual[k].rstrip()+b"\n" for k in cases))
    records = list(map(json.loads, samples.read_bytes().splitlines()))
    require(sorted((r["id"],r["seed"]) for r in records) ==
            sorted((k,s) for k in cases for s in [0,1,42]), "MSE coverage")
    require(all(r["verified"] for r in records), "failed verification")
    run([sys.executable,"-B","bench/check_sampling.py",samples],cwd=home,check=True)


def full_database(p, tmp, db):
    base = ROOT/"research/m07/reports"
    stats = json.loads((base/"reference/trace.json").read_text())
    require(hashlib.sha256(db.read_bytes()).hexdigest() == stats["set_mm_sha256"], "set.mm revision")
    trace = tmp/"trace.tsv"
    result = run([p/"bin/m07","target/deployment",db,"trace",trace],
                 cwd=p/"research/m07", check=True, capture_output=True)
    row = json.loads(result.stdout)
    require(all(row[k] == stats[k] for k in ["theorems","steps","saves","reads"])
            and row["dependencies"] == stats["direct_edges"], "proof totals")
    with gzip.open(base/"setmm/proofs.tsv.gz","rb") as f:
        raw = trace.read_bytes()
        require(raw == f.read() and hashlib.sha256(raw).hexdigest() == stats["sha256"], "proof rows")
    print(f'{row["theorems"]:,} theorem rows identical to the pinned reference, {row["steps"]:,} steps.')


if __name__ == "__main__":
    project = Path(sys.argv[1]).resolve()
    for key in ("ONTOG_ROOT","ONTOG_PREFIX"):
        os.environ.pop(key, None)
    with TemporaryDirectory() as directory:
        tmp = Path(directory)
        layout_checks(tmp)
        results = examples(project, tmp)
        math_checks(project, tmp, results)
        if os.environ.get("SET_MM"):
            full_database(project, tmp, Path(os.environ["SET_MM"]).resolve())
        else:
            print("Set SET_MM to replay the full pinned database.")

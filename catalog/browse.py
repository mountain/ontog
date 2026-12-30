"""Build the self-contained source reader. Run after check.sh from the repo root."""
import argparse
from dataclasses import asdict
import json
from pathlib import Path

from og import DEFAULT, HERE, ROOT, entries, invoke


def collect(project):
    roots = ["catalog/demos/data", "catalog/history", "catalog/sources",
             "research/ontog-kind/profile", "research/ontog-kind/examples"]
    modules = {str(f.relative_to(ROOT)): f.read_text() for d in roots
               for f in sorted((ROOT/d).rglob("*.ontog")) if "target" not in f.parts}
    examples = []
    samples = {"echo":b"hello\n", "relay":b"hello\n", "first":b"one\ntwo\n",
               "zero":b"a\0\0b", "lines":b"3\n6\n5\n8\n", "broadcast":b"hangzhou\n"}
    workbook = json.loads((project/"demos/bank/bank.json").read_text())
    for name, entry in entries().items():
        if entry.source not in modules:
            raise ValueError(entry.source)
        record = asdict(entry)
        data = samples.get(name,b"")
        if data:
            record["stdin"] = repr(data.decode())[1:-1]
        result = invoke(project, entry, data=data, capture=True)
        if result.returncode and name != "double":
            raise ValueError(result.stderr)
        output = (result.stderr if name=="double" else result.stdout).decode()
        if name in ("ward","shifts"):
            rows = list(map(json.loads,output.splitlines()))
            record["excerpt"] = True
            if name=="ward":
                output = "\n".join(json.dumps([r["change"],r["relations"]["answers"]])
                                   for r in rows)
            else:
                output = "\n".join(json.dumps([r["edit"],r["invalidated"]]) for r in rows)
        elif name in ("diagram","multimodal"):
            pos = output.index("<svg")
            record["svg"] = output[pos:]
            output = output[:pos]
        elif entry.host=="geometry":
            task = next(item for item in workbook if item["kind"] == name)
            record["svg"] = task["svg"][-1]
            record["questions"] = task["question"]
        elif output.startswith(("{\"","[")):
            output = json.dumps(json.loads(output), ensure_ascii=False, indent=2)
        if len(output)>3600:
            record["excerpt"] = True
        record["output"] = output[:3600]
        examples.append(record)
    return dict(examples=examples, modules=modules,
                index=(HERE/"index.ontog").read_text(),
                timings=json.loads((ROOT/"research/m07/reports/catalog-pairs.json").read_text()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("file",type=Path)
    parser.add_argument("--project",type=Path,default=DEFAULT)
    args = parser.parse_args()
    payload = json.dumps(collect(args.project.resolve()),ensure_ascii=False).replace("<","\\u003c")
    html = (HERE/"reader.html.in").read_text().replace("/*CATALOG_DATA*/",payload)
    args.file.write_text(html,encoding="utf-8")

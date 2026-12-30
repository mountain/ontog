"""Generate the public samples with the actual Rust binaries. Standard library only."""
import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as xml

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "target/release"
DOCS = ROOT / "docs"
SAMPLES = [
    ("简历", "resume", 42),
    ("城市天气 · 大风降温", "weather", 42),
    ("城市天气 · 午后阵雨", "weather", 19),
    ("城市天气 · 雨后转晴", "weather", 3),
    ("全国要闻 · 冬季", "weather-national", 42),
    ("全国要闻 · 夏季", "weather-national", 5),
]


def run(*args):
    return subprocess.check_output(args, cwd=ROOT, encoding="utf-8")


def stories():
    parts = ["# 读一读 OntoG 的输出",
             "这里的履历和天气数据均为虚构。每段中英文共用同一次选择。"
             "将命令中的 `render` 换成 `explain`，便能逐项找到来源。",
             "本页由 [tools/examples.py](../tools/examples.py) 生成。"
             "相关资料见[标准库](../stdlib/)和[天气简报](weather.md)。"]
    for title, name, seed in SAMPLES:
        args = ("stdlib", name, str(seed))
        view = run(BIN / "ontog-service", "render", *args)
        fields = json.loads(run(BIN / "ontog-service", "draw", *args))
        hit = json.loads(run(BIN / "ontog-service", "reverse", "stdlib", name, "both", *fields[1:]))
        if fields[0] != "ok" or hit[0] != "ok" or hit[3:5] != fields[1:]:
            raise ValueError(f"{args} did not round-trip")
        raw = "\n\n".join(x.strip() for lane in fields[1:] for x in lane.split("｜"))
        if view.strip() != raw:
            raise ValueError(f"render differs from draw for {args}")
        parts.extend([f"## {title}", f"`target/release/ontog-service render stdlib {name} {seed}`",
                      view.strip()])
    return "\n\n".join(parts)+"\n"


def figures(tmp):
    subprocess.run([BIN / "ontog-geo", "--out", tmp, "bank"], cwd=ROOT,
                   stdout=subprocess.DEVNULL, check=True)
    book = Path(tmp)
    pages = json.loads((book/"bank.json").read_text(encoding="utf8"))
    if len(pages) != 32 or len({p["id"] for p in pages}) != 32:
        raise ValueError("expected 32 unique exercises")
    svgs = list(book.glob("*/*.svg"))
    for path in svgs:
        root = xml.parse(path).getroot()
        if root.tag != "{http://www.w3.org/2000/svg}svg":
            raise ValueError(f"not SVG: {path}")
    print(f"{len(pages)} exercises, {len(svgs)} SVGs parsed")
    for stage in ["student", "step1", "answer"]:
        image = (book/stage/"01-chords.svg").read_text(encoding="utf8")
        # Keep the line work legible on light and dark GitHub backgrounds.
        image = image.replace("</title>",'</title><rect width="600" height="420" fill="white"/>',1)
        yield f"images/chords-{stage}.svg", image.rstrip()+"\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail on a stale sample")
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        outputs = {"samples.md": stories(), **dict(figures(tmp))}
    for name, content in outputs.items():
        path = DOCS / name
        if args.check:
            if path.read_text(encoding="utf8") != content:
                raise SystemExit(f"stale sample {name}, rerun python3 tools/examples.py")
        else:
            path.parent.mkdir(exist_ok=True,parents=True)
            path.write_text(content, encoding="utf8")
    print("Verified six bilingual round trips and three diagram previews.")


if __name__ == "__main__":
    main()

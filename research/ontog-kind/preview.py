"""Build a self-contained, script-free preview from the compiled Rust prototype."""
from base64 import b64encode
from html import escape
from pathlib import Path
from subprocess import check_output
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET
import sys

HERE = Path(__file__).resolve().parent
EXAMPLES = HERE / "examples"


def ui(zh, en):
    return f'<span class="zh">{escape(zh)}</span><span class="en" lang="en">{escape(en)}</span>'


def render(relation, inputs, requests):
    """Check shared output bytes across independent projections at a fixed seed."""
    files, traces = {}, []
    for request in requests:
        with TemporaryDirectory() as tmp:
            stdout = check_output(
                ["target/release/ontog-kind", "examples", "page.ontog",
                 relation + ".relation", "42", request, tmp, *inputs.split()],
                cwd=HERE, encoding="utf-8",
            )
            for key in request.split(","):
                data = (Path(tmp) / (key + (".svg" if key == "svg" else ".txt"))).read_bytes()
                if files.setdefault(key, data) != data:
                    raise ValueError(f"projection changed {key} for {inputs}")
            trace = stdout.strip().splitlines()[-1]
            traces.append(f'<b>{escape(request)}</b>\n{escape(trace)}')
    description = ui("对照求值记录", "Compare evaluation traces")
    return files, (f'<details><summary>{description}</summary><pre>seed=42  {escape(inputs)}\n\n'
                   + "\n\n".join(traces) + '</pre></details>')


def pair(files, prefix=""):
    return "".join(f'<p lang="{lang}">{escape(files[prefix + lang].decode())}</p>'
                   for lang in ("zh", "en"))


def weather(inputs):
    files, traces = render("station" if "minimum=" in inputs else "bulletin", inputs, ["headline", "headline,zh,en"])
    return f'<h3>{escape(files["headline"].decode())}</h3>{pair(files)}{traces}'


def geometry(inputs):
    files, traces = render("exercise", inputs, ["zh", "zh,en,svg", "zh,en,solution-zh,solution-en,svg"])
    svg = files["svg"]
    alt = ET.fromstring(svg).findtext("{http://www.w3.org/2000/svg}title")
    uri = "data:image/svg+xml;base64," + b64encode(svg).decode("ascii")
    return (f'<img alt="{escape(alt)}" src="{uri}">{pair(files)}'
            f'<details class="answer"><summary>{ui("展开双语解答", "Bilingual solution")}</summary>'
            f'{pair(files, "solution-")}</details>{traces}')


def chooser(name, heading, note, cases, run):
    parts = [f'<section><h2>{heading}</h2><p class="note">{note}</p><div class="pick">']
    for i, (label, inputs) in enumerate(cases):
        tag = f"{name}-{i}"
        parts.append(f'<input type="radio" name="{name}" id="{tag}" {"checked" if i == 0 else ""}>'
                     f'<label for="{tag}">{label}</label><article>{run(inputs)}</article>')
    return "".join(parts) + "</div></section>"


def sources():
    parts = []
    for name in ("page", "prelude", "weather", "station", "bulletin", "geometry"):
        file = EXAMPLES / (name + ".ontog")
        parts.append(f'<details><summary>{file.name}</summary>'
                     f'<pre>{escape(file.read_text(encoding="utf-8"))}</pre></details>')
    return "".join(parts)


STYLE = """
*{box-sizing:border-box}
body{background:#f7f6f1;color:#193649;font:16px/1.6 system-ui,sans-serif;margin:0 auto;
     width:min(1140px,92%);padding:28px 0 56px}
header,footer{border-top:1px solid #becdca;padding:16px 0}
header{border-top:3px solid #14394d;letter-spacing:.08em;font-size:13px;font-weight:650}
header label{float:right}
input{position:absolute;opacity:0;width:1px;height:1px}
input:focus-visible+label,summary:focus-visible{outline:3px solid #c1834a;outline-offset:3px}
.en,#lang:checked~* .zh{display:none}#lang:checked~* .en{display:inline}
label,summary{cursor:pointer;color:#00695e}
h1,h2,h3{font-family:Georgia,"Noto Serif CJK SC",serif;margin:0;line-height:1.4}
h1{font-size:clamp(27px,4.2vw,43px);letter-spacing:.015em}
h2{font-size:24px}h3{font-size:20px;margin-bottom:14px}
p{margin:10px 0;white-space:pre-line}p[lang=en]{color:#485e6d}
.note,footer{color:#536876;font-size:14px}
main{display:grid;grid-template-columns:1fr 1.24fr;gap:20px;margin:26px 0;align-items:start}
section{min-width:0;background:#fff;border:1px solid #d9e0db;border-radius:14px;padding:clamp(17px,2.4vw,29px)}
.pick{display:flex;flex-wrap:wrap;gap:8px;margin-top:17px}
.pick label{border:1px solid #cadad5;padding:5px 12px;border-radius:8px;font-size:14px}
.pick input:checked+label{background:#00695e;border-color:#00695e;color:white}
article{order:1;display:none;width:100%;min-width:0;padding-top:13px}
input:checked+label+article{display:block}
img{display:block;width:100%;max-height:243px;object-fit:contain;background:#f7faf9;border-radius:12px;margin-bottom:14px}
details{margin-top:16px;padding-top:12px;border-top:1px solid #dee6e1}
summary{font-size:14px;font-weight:650}
.answer summary{color:#995019}
pre{white-space:pre-wrap;overflow-wrap:anywhere;background:#102d3d;color:#f2f3ed;border-radius:8px;
    padding:16px;font:13px/1.6 ui-monospace,monospace}
pre b{color:#82e1cc}
footer{margin-top:24px}
@media(max-width:820px){main{grid-template-columns:1fr}body{padding-top:14px}}
"""


def html():
    reports = chooser("weather", ui("天气简报", "Weather bulletin"),
                      ui("模拟数据。标题只读取观测值，正文还要求出温差。",
                         "Synthetic data. Only the full bulletin needs the temperature range."),
                      [(ui("杭州 · 阵雨", "Hangzhou · Showers"), "city=hangzhou outlook=showers"),
                       (ui("杭州 · 晴", "Hangzhou · Clear"), "city=hangzhou outlook=clear"),
                       (ui("南京", "Nanjing"), "city=nanjing"),
                       (ui("输入 17 / 31℃", "Input 17 / 31°C"), "minimum=17 maximum=31")], weather)
    problems = chooser("geometry", ui("几何题", "Geometry exercise"),
                       ui("指定直角边 AC。题面、图与解答共享同一次选择。",
                          "Choose leg AC. The question, figure and solution share a single selection."),
                       [(f"AC = {leg}", f"leg={leg}") for leg in (5, 3, 6, 8)], geometry)
    return f"""<!doctype html>
<html lang="zh-CN"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>OntoG · 按需求值 / Evaluation on demand</title><style>{STYLE}</style>
<body>
<input id="lang" type="checkbox">
<header><label for="lang">{ui("English", "中文")}</label>OntoG  /  v0.0.2 · {ui("研究原型", "Research prototype")}</header>
<h1>{ui("共用绑定，按需求值", "Shared bindings, on-demand results")}</h1>
<p class="note">{ui("选择样本，再展开求值记录。所有结果均由 Rust 预先生成，浏览器只切换样本。",
"This page displays precomputed Rust results. Select a sample and expand its traces to compare requests.")}</p>
<main>{reports}{problems}</main>
<section><h2>{ui("对照源码", "Source files")}</h2>
<p class="note">{ui("从 page.ontog 看调用方式，再看 prelude.ontog 如何指定程序接口和表征。",
"Start with the calls in page.ontog, then inspect the interface and representations in prelude.ontog.")}</p>
{sources()}</section>
<footer>{ui("各组对照均使用相同输入和种子 42 独立运行。生成本页时已逐字节核对重复请求的输出。",
"Each comparison uses independent runs with the same inputs and seed 42. Shared outputs were checked byte for byte.")}</footer>
</body></html>"""


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: python3 preview.py OUTPUT.html")
    Path(sys.argv[1]).write_text(html(), encoding="utf-8")

"""Build an offline, bilingual view of the exported proof, with no server."""
import json
from pathlib import Path
import sys
from witness import inspect

data = json.loads(Path("reports/setmm/axregszf.json").read_text())
inspect(data)
template = Path("bench/viewer.html").read_text()
text = json.dumps({k: v["rows"] for k, v in data.items()}, separators=(",", ":")).replace("<", "\\u003c")
Path(sys.argv[1]).write_text(template.replace("%%RELATIONS%%", text))

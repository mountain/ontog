"""Expand just the calendar in a disposable deployment. No source edits."""
from datetime import date, timedelta
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

root = Path(__file__).resolve().parents[1]
with TemporaryDirectory() as temp:
    scene = shutil.copytree(root/'target/scene', Path(temp)/'target/scene')
    path = scene/'examples/queries/data/calendar.relation'
    header = path.read_text().splitlines()[0]
    start = date(2026,12,28)
    with path.open('w') as f:
        print(header,file=f)
        for i in range(5000):
            for shift in ['day','night']:
                print(f'\n{shift}-{i+1}\ncentral\n{start+timedelta(days=i)}\n{shift}',file=f)
    raw = subprocess.check_output([root/'target/release/examples/calendar'],cwd=temp,timeout=90)
    outcome = json.loads(raw)
    outcome["rows"] = 10000
    for metric in ["local_work","undo_work","wide_read_one_work"]:
        assert len({r[metric] for r in outcome['windows']}) == 1
    print(json.dumps(outcome,indent=2,sort_keys=True))

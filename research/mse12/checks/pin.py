"""Explicit authoring step. Never update pins during replay."""
import os
import subprocess
import sys
from pathlib import Path
binary=Path(sys.argv[1]).resolve()
read=subprocess.check_output([binary,"digests"],env=dict(os.environ,ONTOG_ROOT=str(Path.cwd())),text=True)
head="{namespace:space}｜{library:origin}｜{revision:revision}｜{digest:digest}\n"
for row in read.splitlines():
    name,digest=row.split("\t")
    head+=f"\n{name}\nurn:ontog:packages:{name}\ntrial-8\n{digest}\n"
Path("libraries.schemeta").write_text(head,encoding="utf8")

"""Isolate the memory cost of retained edges and the seven pinned graphs.
Queries and JSON proof export are deliberately outside this comparison.
"""
import json
import shutil
import sys
from pathlib import Path
from statistics import median
from tempfile import TemporaryDirectory

from setmm import LABELS, ROOT, REF, full, require, run


def measure(out):
    source = full()
    out.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory() as folder, out.open('x') as log:
        folder = Path(folder)
        arms = ['default', 'release-edges', 'landmarks']
        for arm in arms:
            shutil.copytree(ROOT, folder / arm)
        cfg = folder / 'release-edges/data/lifetimes.relation'
        cfg.write_text(cfg.read_text().replace('dependencies\ndatabase', 'dependencies\ntheorem'))
        with (folder / 'landmarks/data/landmarks.relation').open('a') as names:
            names.write('\n' + '\n\n'.join(LABELS) + '\n')
        for trial in range(3):
            for arm in arms[trial:] + arms[:trial]:
                row = run(source, folder / arm)
                print(json.dumps(dict(arm=arm, trial=trial, **row)), file=log, flush=True)
                print(trial, arm, row['wall_ns'], row['peak_rss_kib'], flush=True)


def check(out):
    data = [json.loads(line) for line in out.read_text().splitlines()]
    require(len(data) == 9 and len({r['cpu'] for r in data}) == 1, 'wrong trials')
    for arm in ('default', 'release-edges', 'landmarks'):
        rows = [r for r in data if r['arm'] == arm]
        require([r['trial'] for r in rows] == [0, 1, 2], 'missing round')
        for r in rows:
            require(r['retained_graphs'] == (len(LABELS) if arm == 'landmarks' else 0), 'pin')
            require(r['retained_edges'] == (0 if arm == 'release-edges' else REF['direct_edges']), 'edges')
            require(r['events'] == 28283452 and r['proofs'] == 16232284, 'proof work')
            for key in ('theorems', 'steps', 'saves', 'reads'):
                require(r[key] == REF[key], key)
        print(arm, median(r['wall_ns'] for r in rows) / 1e9,
              median(r['peak_rss_kib'] for r in rows) / 1024)


if __name__ == '__main__':
    _, mode, dest = sys.argv
    path = Path(dest) / 'residency.jsonl'
    if mode == 'measure':
        measure(path)
    check(path)

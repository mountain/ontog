"""Linux supplementary CPU check. Measure the whole command, including load,
serialization, the fresh-solve control and seed 0. No timing subtraction.
"""
import itertools
import json
import os
from pathlib import Path
import resource
from statistics import median
import subprocess
import sys

from compare_prefix import compare, index
from propagate_summary import BUILDS


def child_time():
    r = resource.getrusage(resource.RUSAGE_CHILDREN)
    return r.ru_utime + r.ru_stime


def sample(data, roots):
    reference = index(data / 'full', 'cycles', 101)
    env = {k: v for k, v in os.environ.items() if k not in ('ONTOG_ROOT', 'ONTOG_PREFIX')}
    with (data / 'cpu.jsonl').open('w') as f:
        for i, order in enumerate(itertools.permutations(BUILDS)):
            for name in order:
                start = child_time()
                output = subprocess.check_output(
                    ['target/release/mse5', 'bench', '0', '101', 'C2'],
                    cwd=roots[name], env=env, text=True)
                elapsed = round(1e6 * (child_time() - start))
                rows = [json.loads(line) for line in output.splitlines()]
                if [(r['id'], r['seed']) for r in rows] != [('C2', s) for s in range(101)]:
                    raise ValueError((i, name))
                compare({('C2', r['seed']): r for r in rows}, reference, name)
                print(json.dumps([i, name, elapsed]), file=f)


def check(data):
    rows = [json.loads(x) for x in (data / 'cpu.jsonl').read_text().splitlines()]
    keys = [[i, name] for i, order in enumerate(itertools.permutations(BUILDS)) for name in order]
    if [r[:2] for r in rows] != keys or any(type(r[2]) != int or r[2] <= 0 for r in rows):
        raise ValueError('incomplete CPU sample')
    return {name: median(r[2] for r in rows if r[1] == name) / 1000 for name in BUILDS}


if __name__ == '__main__':
    data = Path(sys.argv[1]).resolve()
    if len(sys.argv) > 2:
        projects = [Path(p).resolve() / 'research/mse12' for p in sys.argv[2:]]
        sample(data, dict(zip(BUILDS, projects + [Path(__file__).resolve().parents[2]], strict=True)))
    print(json.dumps({'process_ms_101': check(data)}, indent=2))

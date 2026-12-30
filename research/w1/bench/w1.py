"""Measure W1 in fresh Linux processes. Run stage.py and build release examples first."""
import argparse
import csv
import io
import json
import math
import statistics
import subprocess
from pathlib import Path

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('out', type=Path)
parser.add_argument('--check', action='store_true')
parser.add_argument('--cold', type=int, default=21)
parser.add_argument('--warm', type=int, default=201)
parser.add_argument('--heap', type=int, default=21)
args = parser.parse_args()
if min(args.cold, args.warm, args.heap) < 1:
    parser.error('sample counts must be positive')
if not args.check:
    args.out.mkdir(parents=True, exist_ok=True)


def run(mode, count):
    binary = root / 'target' / 'release' / 'examples' / mode
    data = subprocess.check_output([binary, str(count)], cwd=root, text=True)
    rows = list(map(json.loads, data.splitlines()))
    assert len(rows) == (count + 2 if count else 1)
    return rows


def sample(mode, count):
    def path(label):
        return args.out / f'{label}-{mode}.jsonl'
    if args.check:
        cold, warm = [list(map(json.loads, path(label).read_text().splitlines()))
                      for label in ('cold', 'warm')]
        assert len(cold) == args.cold
    else:
        cold = [run(mode, 0)[0] for _ in range(args.cold)]
        warm = run(mode, count)
        for label, rows in [('cold', cold), ('warm', warm)]:
            path(label).write_text(''.join(json.dumps(x) + '\n' for x in rows))
    # First two warm-process records are the startup and one untimed-in-summary cycle.
    assert [row['i'] for row in warm[1:]] == list(range(count + 1))
    samples = {k: [row[k] for row in cold] for k in ('load', 'first')}
    for row in warm[2:]:
        for key, value in row.items():
            if key in ('after', 'i'):
                continue
            if isinstance(value, dict):
                for op, cost in value.items():
                    samples.setdefault(f'{key}.{op}', []).append(cost)
            else:
                samples.setdefault(key, []).append(value)
    rss = dict(load_kib=statistics.median(x['loaded'][0] for x in cold),
               first_kib=statistics.median(x['after'][0] for x in cold),
               end_kib=warm[-1]['after'][0], peak_kib=warm[-1]['after'][1])
    return samples, rss


def profile(name, ns, heaps):
    # Heap samples are [initial live, peak above initial, final live, traffic, calls].
    def heap(f):
        return round(statistics.median(map(f, heaps)) / 1024, 3)
    return dict(phase=name, timings=len(ns), heap_samples=len(heaps),
                median_us=statistics.median(ns)/1000,
                p95_us=sorted(ns)[math.ceil(len(ns)*.95)-1]/1000,
                median_peak_kib=heap(lambda x: x[1]),
                max_peak_kib=round(max(x[1] for x in heaps)/1024, 3),
                median_live_delta_kib=heap(lambda x: x[2]-x[0]),
                median_traffic_kib=heap(lambda x: x[3]))


timings, rss_kib = sample('time', args.warm)
allocations, _ = sample('heap', args.heap)
assert timings.keys() == allocations.keys()
rows = [profile(k, t, allocations[k]) for k, t in timings.items()]
stream = io.StringIO(newline='')
writer = csv.DictWriter(stream, rows[0].keys(), delimiter='\t', lineterminator='\n')
writer.writeheader()
writer.writerows(rows)
summary = dict(timing_process_rss=rss_kib, profile=rows)
for filename, data in [('profile.tsv', stream.getvalue()),
                       ('summary.json', json.dumps(summary, indent=2) + '\n')]:
    if args.check:
        assert (args.out / filename).read_text() == data
    else:
        (args.out / filename).write_text(data)
print(rss_kib)
print(stream.getvalue())

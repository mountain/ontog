"""Use independent processes for clocks and heap probes. Recompute all summaries from JSONL."""
import argparse, csv, io, json, math, os, subprocess
from pathlib import Path
from statistics import median

if not __debug__:
    raise SystemExit('Use Python without -O.')
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("mode",choices=['measure','check'])
p.add_argument("out",type=Path)
a=p.parse_args()
folder=a.out
if a.mode=='measure':
    folder.mkdir(parents=True,exist_ok=False)
    cpus=sorted(os.sched_getaffinity(0))
    os.sched_setaffinity(0,{cpus[len(cpus)//2]})

def trace(name,n):
    def run(size):
        return subprocess.check_output([Path('target/release/examples/sets_'+name),str(size)])
    def load(cold):
        f=folder/(('cold-' if cold else 'warm-')+name+'.jsonl')
        if a.mode=='measure':
            f.write_bytes(b''.join(run(0) for _ in range(21)) if cold else run(n))
        return list(map(json.loads,f.read_text().splitlines()))
    cold=load(True)
    warm=load(False)
    assert len(cold)==21 and len(warm)==n+2
    assert [r['i'] for r in warm[1:]]==list(range(n+1))
    records={k:[r[k] for r in cold] for k in ['load','first']}
    for k in sorted(set(warm[1])-{'i','tries'}):
        records[k]=[r[k] for r in warm[2:]]
    extra=dict(rss_load_kib=median(r['loaded_kib'] for r in cold),
               rss_first_kib=median(r['first_kib'] for r in cold),
               attempts=sum(r['tries'] for r in warm[2:]),
               median_attempts=median(r['tries'] for r in warm[2:]))
    return records,extra

times,rss=trace('time',300)
heaps,_=trace('heap',40)
assert len(times)==31 and times.keys()==heaps.keys()
rows=[]
for k,v in times.items():
    h=heaps[k]
    assert all(len(r)==5 and r[0]+r[1]>=r[2] and r[1]>=0 for r in h)
    rows.append(dict(operation=k,n=len(v),heaps=len(h),median_us=median(v)/1000,
          p95_us=sorted(v)[math.ceil(.95*len(v))-1]/1000,
          extra_peak_bytes=median(r[1] for r in h),net_bytes=median(r[2]-r[0] for r in h),
          allocated_bytes=median(r[3] for r in h),calls=median(r[4] for r in h)))
buf=io.StringIO()
w=csv.DictWriter(buf,fieldnames=rows[0],delimiter='\t',lineterminator='\n')
w.writeheader()
w.writerows(rows)
for name,contents in [('profile.tsv',buf.getvalue()),('summary.json',json.dumps(dict(info=rss,rows=rows),indent=2)+'\n')]:
    f=folder/name
    if a.mode=='measure': f.write_text(contents)
    else: assert f.read_text()==contents,name
print(rss)
print(buf.getvalue())

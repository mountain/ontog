"""Paired five-stage timings with a cached W1 conclusion in the same process."""
from pathlib import Path
from statistics import median
import sys, json, os, subprocess
from resource import getrusage, RUSAGE_CHILDREN

root = Path(__file__).resolve().parents[1]
mse = root.parent / 'mse12'
sys.path.insert(0, str(mse / 'bench/mse5'))
from compare_prefix import compare, times, index, PHASES, FIELDS
FIELDS.extend(['entered','prefix_cuts','skipped_slots'])
arms = ['alone','resident']

def cpu():
    r=getrusage(RUSAGE_CHILDREN)
    return r.ru_utime+r.ru_stime

def measure(out):
    out.mkdir(exist_ok=False,parents=True)
    core=max(os.sched_getaffinity(0))
    os.sched_setaffinity(0,{core})
    env = {k:v for k,v in os.environ.items() if k not in ('ONTOG_PREFIX','ONTOG_ROOT')}
    with (out/'runs.jsonl').open('w') as f:
        for i in range(10):
            for arm in arms[::1 if i%2==0 else -1]:
                start=cpu()
                raw=subprocess.check_output([root/'target/release/examples/resident',arm,str(10*i),'11'],cwd=mse,env=env)
                elapsed=cpu()-start
                info,*rows=map(json.loads,raw.splitlines())
                print(json.dumps(dict(arm=arm,block=i,core=core,cpu_s=elapsed,load=info,rows=rows),ensure_ascii=False),file=f,flush=True)
                print(i,arm,round(elapsed,3),flush=True)

def check(out):
    ref=index(root/'reports/mse/main','cycles',101)
    runs=list(map(json.loads,(out/'runs.jsonl').read_text().splitlines()))
    assert [(r['block'],r['arm']) for r in runs]==[(i,a) for i in range(10) for a in arms[::1 if i%2==0 else -1]]
    assert len({r['core'] for r in runs})==1
    summary={}
    for name in arms:
        rs=[r for r in runs if r['arm']==name]
        blocks=[]
        all_rows=[]
        for r in rs:
            rows=[x for x in r['rows'] if 'seed' in x]
            assert len(rows)==132 and len(r['rows'])==143
            observed={(x['id'],x['seed']):x for x in rows}
            assert set(observed)=={k for k in ref if 10*r['block']<=k[1]<=10*r['block']+10}
            compare(observed,ref,name)
            warm=[x for x in rows if x['seed']>10*r['block']]
            blocks.append(sum(x['total_ns'] for x in warm)/1e6)
            all_rows.extend(warm)
        assert len(all_rows)==1200
        summary[name]=dict(warm=times(all_rows),blocks_ms=blocks,cpu_s=sum(r['cpu_s'] for r in rs),
            rss_before_kib=median(r['load']['before'][0] for r in rs),rss_after_kib=median(r['load']['after'][0] for r in rs),
            rss_delta_kib=median(r['load']['after'][0]-r['load']['before'][0] for r in rs),
            extra_ms=median(r['load']['extra_ns'] for r in rs)/1e6,
            hwm_kib=max(x['rss'][1] for r in rs for x in r['rows'] if 'rss' in x))
    summary['paired_block_median_pct']=median((b/a-1)*100 for a,b in zip(*(summary[n]['blocks_ms'] for n in arms)))
    return json.dumps(summary,indent=2,sort_keys=True)+'\n'

if __name__=='__main__':
    out=Path(sys.argv[2]).resolve()
    path=out/'summary.json'
    if sys.argv[1]=='measure':
        measure(out)
        path.write_text(check(out))
    elif sys.argv[1]=='check':
        assert path.read_text()==check(out)
    else:
        raise SystemExit('use measure|check PATH')
    print(path.read_text())

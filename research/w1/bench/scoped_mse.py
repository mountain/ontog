"""Compare 6 private inquiries to 6 scenes on a shared board, both resident.
Run from research/w1 after stage.py and cargo build --release --locked --example scoped_mse.
    python3 -B bench/scoped_mse.py measure /new/path
    python3 -B bench/scoped_mse.py check reports/scope-mse
Each arm keeps the W1 results idle while the mathematical evaluator runs.
The allocation and RNG controls run separately against the unmodified math crate.
"""
import json
import os
from pathlib import Path
from resource import getrusage, RUSAGE_CHILDREN
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

root = Path(__file__).resolve().parents[1]
mse = root.parent / 'mse12'
sys.path.insert(0, str(mse / 'bench/mse5'))
from compare_prefix import compare, times, index, heap, FIELDS

FIELDS.extend(['entered', 'prefix_cuts', 'skipped_slots'])
arms = ['separate', 'scoped']
pairs = [(i,a) for i in range(10) for a in arms[::1 if i % 2 == 0 else -1]]
env = {k:v for k,v in os.environ.items() if k not in ('ONTOG_PREFIX','ONTOG_ROOT','CARGO_TARGET_DIR')}


def cpu():
    r = getrusage(RUSAGE_CHILDREN)
    return r.ru_utime + r.ru_stime


def controls(out):
    out.mkdir(exist_ok=False, parents=True)
    with TemporaryDirectory() as tmp:
        e = dict(env, CARGO_TARGET_DIR=tmp)
        subprocess.run(['sha256sum','--quiet','-c','bench/mse5/frozen.sha256'],cwd=mse,check=True)
        subprocess.run(['cargo','build','--locked','--release','--example','mse5_heap'],cwd=mse,env=e,check=True)
        log = subprocess.check_output(['cargo','test','--locked','--release','--bin','mse5','--','--nocapture'],
                                      cwd=mse,env=e,text=True)
        rng, = [ln[ln.index('Compared '):] for ln in log.splitlines() if 'complete RNG states' in ln]
        (out/'rng.txt').write_text(rng+'\n')
        data = subprocess.check_output([Path(tmp)/'release/examples/mse5_heap','21'],cwd=mse,env=e)
        (out/'allocations.jsonl').write_bytes(data)


def measure(out):
    core = max(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {core})
    exe = root/'target/release/examples/scoped_mse'
    with (out/'runs.jsonl').open('x') as f:
        for i,arm in pairs:
            start = cpu()
            raw = subprocess.check_output([exe,arm,str(10*i),'11'],cwd=mse,env=env)
            elapsed = cpu()-start
            info,*rows = map(json.loads,raw.splitlines())
            print(json.dumps(dict(arm=arm,block=i,core=core,cpu_s=elapsed,load=info,rows=rows),
                             ensure_ascii=False),file=f,flush=True)
            print(i,arm,round(elapsed,3),flush=True)


def check(out):
    ref = index(mse/'reports/domain/relations','cycles',101)
    runs = list(map(json.loads,(out/'runs.jsonl').read_text().splitlines()))
    assert [(r['block'],r['arm']) for r in runs] == pairs
    assert len({r['core'] for r in runs}) == 1
    summary = {}
    for name in arms:
        rs = [r for r in runs if r['arm']==name]
        blocks, all_rows, emitted = [], [], []
        for r in rs:
            rows = [x for x in r['rows'] if 'seed' in x]
            assert len(rows)==132 and len(r['rows'])==143
            observed = {(x['id'],x['seed']):x for x in rows}
            assert set(observed)=={k for k in ref if 10*r['block']<=k[1]<=10*r['block']+10}
            compare(observed,ref,name)
            warm = [x for x in rows if x['seed']>10*r['block']]
            emitted.extend(warm if r['block'] else rows)
            blocks.append(sum(x['total_ns'] for x in warm)/1e6)
            all_rows.extend(warm)
        assert len(all_rows)==1200 and len(emitted)==1212
        with TemporaryDirectory() as tmp:
            records = Path(tmp)/'cycles.jsonl'
            records.write_text(''.join(json.dumps(r)+'\n' for r in emitted))
            subprocess.run([sys.executable,'-B','bench/check_sampling.py',records],cwd=mse,env=env,check=True)
        summary[name] = dict(warm=times(all_rows),blocks_ms=blocks,cpu_s=sum(r['cpu_s'] for r in rs),
            rss_before_kib=median(r['load']['before'][0] for r in rs),
            rss_loaded_kib=median(r['load']['loaded'][0] for r in rs),
            rss_after_kib=median(r['load']['after'][0] for r in rs),
            rss_setup_kib=median(r['load']['after'][0]-r['load']['loaded'][0] for r in rs),
            rss_delta_kib=median(r['load']['after'][0]-r['load']['before'][0] for r in rs),
            math_ms=median(r['load']['math_ns'] for r in rs)/1e6,
            lab_ms=median(r['load']['lab_ns'] for r in rs)/1e6,
            six_queries_ms=median(r['load']['setup_ns'] for r in rs)/1e6,
            hwm_kib=max(x['rss'][1] for r in rs for x in r['rows'] if 'rss' in x))
    a,b = [summary[n] for n in arms]
    deltas = [(y/x-1)*100 for x,y in zip(a['blocks_ms'],b['blocks_ms'])]
    summary['paired'] = dict(block_median_pct=median(deltas),slower_blocks=sum(x>0 for x in deltas),
        total_pct=(b['warm']['sum_ms']/a['warm']['sum_ms']-1)*100,
        child_cpu_pct=(b['cpu_s']/a['cpu_s']-1)*100)
    alloc = index(out,'allocations',21)
    old = index(mse/'reports/domain/relations','allocations',21)
    def probes(r):
        return [(p,e-b,t,c) for b,p,e,t,c in r['phases']+[r['fresh']]]
    for k,r in alloc.items():
        assert (r['attempts'],r['rows'])==(ref[k]['attempts'],len(ref[k]['rows']))
        if k[1]:
            assert probes(r)==probes(old[k]) and r['extra_peak']==old[k]['extra_peak']
    # Keep cold-start deltas visible. Path and process ID lengths can affect
    # load and first touches. Restrict the allocation invariant to warm runs.
    summary['cold_peak_deltas_bytes'] = sorted({r['extra_peak']-old[k]['extra_peak']
                                                 for k,r in alloc.items() if not k[1]})
    summary['math_heap'] = heap([r for (_,s),r in alloc.items() if s])
    summary['rng'] = (out/'rng.txt').read_text().strip()
    attempts = sum(r['attempts'] for r in ref.values())
    assert summary['rng']==f"Compared {attempts} complete RNG states, {sum(r['prefix_cuts'] for r in ref.values())} cuts and {len(ref)} first hits."
    return json.dumps(summary,indent=2,sort_keys=True)+'\n'


if __name__=='__main__':
    out=Path(sys.argv[2]).resolve()
    path=out/'summary.json'
    if sys.argv[1]=='measure':
        controls(out)
        measure(out)
        path.write_text(check(out))
    elif sys.argv[1]=='check':
        assert path.read_text()==check(out)
    else:
        raise SystemExit('use measure|check PATH')
    print(path.read_text())

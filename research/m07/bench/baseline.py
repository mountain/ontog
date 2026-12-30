"""Reproduce the M0.6 limit and vary lifetimes on exactly the same prefix."""
import json, os, sys, subprocess, tempfile, time, shutil
from pathlib import Path
from reference import require,sha
from setmm import full,ROOT,BIN
OLD=BIN.with_name('baseline')
def timed(args,cpu,budget):
    t=time.perf_counter_ns()
    with subprocess.Popen(args,stdout=subprocess.PIPE,stderr=subprocess.PIPE,
                          preexec_fn=lambda:os.sched_setaffinity(0,{cpu})) as p:
        _,status,usage=os.wait4(p.pid,0)
        p.returncode=os.waitstatus_to_exitcode(status)
        elapsed=time.perf_counter_ns()-t
        out,err=p.communicate()
    if budget:
        require(p.returncode==1 and b'interval event budget exceeded' in err,err)
        result={'error':'interval event budget exceeded'}
    else:
        require(p.returncode==0,err)
        result=json.loads(out)
    return dict(cpu=cpu,wall_ns=elapsed,peak_rss_kib=usage.ru_maxrss,**result)

def run(mode,out):
    source=full()
    cpu=min(os.sched_getaffinity(0))
    if mode=='full':
        r=timed([OLD,source],cpu,True)
        (out/'m06-full.json').write_text(json.dumps(r,indent=2)+'\n')
        print(r)
        return
    with tempfile.TemporaryDirectory() as t:
        t=Path(t)
        # Exact byte offsets of two top-level statement boundaries in the pinned file.
        raw=source.read_bytes()[:597468]
        del_source=t/'prefix.mm'
        nxt=t/'next.mm'
        nxt.write_bytes(raw)
        del_source.write_bytes(raw[:597049])
        pin=shutil.copytree(ROOT,t/'keep')
        cfg=pin/'data/lifetimes.relation'
        cfg.write_text(cfg.read_text().replace('proof-graph\ntheorem','proof-graph\ndatabase'))
        arms={'m06':[OLD,del_source],'release':[BIN,ROOT,del_source],'keep':[BIN,pin,del_source]}
        results=[]
        for i in range(3):
            for arm in list(arms)[i:]+list(arms)[:i]:
                row=timed(arms[arm],cpu,False)
                require((row['theorems'],row['steps'],row['checks'])==(1732,33215,7099),'prefix outcome')
                if arm=='m06':require(row['events']==65517,'wrong prefix')
                else:require(row['retained_graphs']==(1732 if arm=='keep' else 0),'wrong policy')
                results.append(dict(arm=arm,trial=i,**row))
        results.extend([dict(arm='m06-next',**timed([OLD,nxt],cpu,True)),
                        dict(arm='m07-next',**timed([BIN,ROOT,nxt],cpu,False))])
        require(results[-1]['theorems']==1733,'prefix not extended')
        (out/'prefix.json').write_text(json.dumps(dict(prefix=sha(del_source),next=sha(nxt),rows=results),indent=2)+'\n')
        print('Prefix 1732 and 1733 checked')
if __name__=='__main__':
    mode,d=sys.argv[1:]
    out=Path(d)
    out.mkdir(exist_ok=True,parents=True)
    run(mode,out)

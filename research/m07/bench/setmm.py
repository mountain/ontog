"""All timings use one CPU and fresh processes, no TSV or explanation export."""
import os, json, time, tempfile, subprocess, hashlib, sys, shutil, gzip
from pathlib import Path
from statistics import median
from reference import require, sha, timed, mutate, MUTATIONS, SET_SHA, VERIFY_SHA, COUNT, REPORTS

BIN=Path("target/release/examples/stream")
ROOT=Path("target/deployment")
REF=json.loads((REPORTS/"trace.json").read_text())
LABELS=['idi','merco1lem13','axregszf','fourierdlem103','fouriersw','bdayfinbndlem1','young2d']
def full():
    source=Path(os.environ["SET_MM"])
    require(sha(source)==SET_SHA,'wrong database')
    return source

def run(mm,root=ROOT,*args,cpu=None,damaged=False,env=None):
    cpu=min(os.sched_getaffinity(0)) if cpu is None else cpu
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        start=time.perf_counter_ns()
        with subprocess.Popen([BIN,root,mm,*args],stdout=out,stderr=err,env=env,
                             preexec_fn=lambda:os.sched_setaffinity(0,{cpu})) as p:
            _,status,r=os.wait4(p.pid,0)
            p.returncode=os.waitstatus_to_exitcode(status)
        elapsed=time.perf_counter_ns()-start
        out.seek(0)
        err.seek(0)
        problems=err.read().decode().strip()
        if damaged:
            require(p.returncode==1 and "InvalidData" in problems and "young2d:" in problems,problems)
            return problems
        require(p.returncode==0,problems)
        stats=json.load(out)
        for key in ('theorems','steps','saves','reads'):
            require(stats[key]==REF[key],key)
        require(stats['dependencies']==REF['direct_edges'],'edges')
        require(stats['checks']==1953230 and stats['events']==28283452,'interval totals')
        return dict(cpu=cpu,wall_ns=elapsed,peak_rss_kib=r.ru_maxrss,**stats)

def measure(output):
    source=full()
    verifier=Path(os.environ['PROOF_SCAFFOLD_MMVERIFY'])
    require(sha(verifier)==VERIFY_SHA,'wrong verifier')
    cpu=min(os.sched_getaffinity(0))
    with (output/'runs.jsonl').open('x') as f:
        for i in range(3):
            for arm in (['rust','python'] if i%2==0 else ['python','rust']):
                result=run(source,cpu=cpu) if arm=='rust' else timed(source,verifier,cpu)
                print(json.dumps(dict(arm=arm,round=i,**result)),file=f,flush=True)
                print(i,arm,result['wall_ns']/1e9,result['peak_rss_kib'],flush=True)

def trials(output):
    data=list(map(json.loads,(output/'runs.jsonl').read_text().splitlines()))
    require(len(data)==6 and len({r['cpu'] for r in data})==1,'same CPU')
    result={}
    for arm in ('rust','python'):
        rows=[r for r in data if r['arm']==arm]
        require([r['round'] for r in rows]==[0,1,2],'rounds')
        for r in rows:
            if arm=='rust':
                require(r['theorems']==COUNT and r['events']==28283452 and not r['retained_graphs'],'incomplete')
            else:
                require(r['sha256']==SET_SHA and r['mmverify_sha256']==VERIFY_SHA and r['labels_entered']==COUNT and r['label_sha256']==REF['label_sha256'],'wrong script or input')
        result[arm]=dict(wall_s=median(r['wall_ns'] for r in rows)/1e9,
                         rss_mib=median(r['peak_rss_kib'] for r in rows)/1024)
    return result

def validate(output):
    source=full()
    with tempfile.TemporaryDirectory() as tmp:
        tmp=Path(tmp)
        for mode in ['trace','audit']:
            path=tmp/(mode+'.tsv')
            result=run(source,ROOT,mode,path)
            require(sha(path)==REF['sha256'],'reference trace')
            if mode=='trace':
                (output/'proofs.tsv.gz').write_bytes(gzip.compress(path.read_bytes(),mtime=0))
            else: require(path.read_bytes()==(tmp/'trace.tsv').read_bytes(),'replay differs')
            result['sha256']=sha(path)
            write(output,mode,result)
        saved=json.loads((REPORTS/'negative.json').read_text())
        result={}
        for name in MUTATIONS:
            path=tmp/(name+'.mm')
            mutate(source,name,path)
            msg=run(path,damaged=True)
            require(sha(path)==saved[name]['sha256'],'different mutation')
            require(('claim-mismatch' if name=='wrong-claim' else 'bad proof character') in msg,msg)
            result[name]=dict(sha256=sha(path),error=msg)
        write(output,'negative',result)

def policies(output):
    source=full()
    with tempfile.TemporaryDirectory() as tmp:
        tmp=Path(tmp)
        files={}
        for mode in ['default','release-edges','landmarks']:
            root=shutil.copytree(ROOT,tmp/mode)
            if mode=='landmarks':
                with (root/'data/landmarks.relation').open('a') as f:
                    f.write('\n'+'\n\n'.join(LABELS)+'\n')
            if mode=='release-edges':
                cfg=root/'data/lifetimes.relation'
                cfg.write_text(cfg.read_text().replace('dependencies\ndatabase','dependencies\ntheorem'))
            env=dict(os.environ,ONTOG_SAMPLE=str(root))
            result=run(source,root,'sample',*LABELS,env=env)
            for rec in result['samples']:
                name=rec['label']
                path=root/(str(rec['ordinal'])+'.json')
                if mode=='default':files[name]=path
                require(files[name].read_bytes()==path.read_bytes(),name+' differs')
                rec['sha256']=sha(path)
            write(output,mode,result)

def write(out,mode,data):
    print(mode,"ok",flush=True)
    (out/(mode+'.json')).write_text(json.dumps(data,indent=2,sort_keys=True)+'\n')
def check(out):
    print(trials(out))
    check_replay(out)
    prefix=json.loads((out/'prefix.json').read_text())['rows']
    for mode in ['m06','release','keep']:
        rows=[r for r in prefix if r['arm']==mode]
        require(len(rows)==3 and all((r['checks'],r['steps'],r['theorems'])==(7099,33215,1732) for r in rows),'prefix')
        if mode!='m06':
            require(all(r['retained_graphs']==(0 if mode=='release' else 1732) for r in rows),'policy')
    require(prefix[-2]['error']=='interval event budget exceeded' and prefix[-1]['theorems']==1733,'prefix limit')
    require(json.loads((out/'m06-full.json').read_text())['error']=='interval event budget exceeded','baseline')
def check_replay(out):
    load=lambda n:json.loads((out/(n+'.json')).read_text())
    data=gzip.decompress((out/'proofs.tsv.gz').read_bytes())
    require(hashlib.sha256(data).hexdigest()==REF['sha256']==load('trace')['sha256']==load('audit')['sha256'],'TSV mismatch')
    for name,info in load('negative').items():
        require(info['sha256']==json.loads((REPORTS/'negative.json').read_text())[name]['sha256'] and 'young2d' in info['error'],'invalid control')
    require(set(load('negative'))==set(MUTATIONS),'missing control')
    hashes={}
    for mode in ('default','release-edges','landmarks'):
        r=load(mode)
        require(r['retained_graphs']==(len(LABELS) if mode=='landmarks' else 0),'graph count')
        require(r['retained_edges']==(0 if mode=='release-edges' else REF['direct_edges']),'edge count')
        require([x['label'] for x in r['samples']]==LABELS,'missing samples')
        for rec in r['samples']:
            require(rec['replayed']==(mode!='landmarks') and rec['deps_replayed']==(mode=='release-edges'),'unexpected replay')
            require(hashes.setdefault(rec['label'],rec['sha256'])==rec['sha256'],'export changed')
    print('All proof rows, controls and replay policies agree.')
if __name__=='__main__':
    choice,out=sys.argv[1:]
    out=Path(out)
    out.mkdir(parents=True,exist_ok=True)
    {'measure':measure,'validate':validate,'policies':policies,'check':check,'check-replay':check_replay}[choice](out)

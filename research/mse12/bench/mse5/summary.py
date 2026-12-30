"""Summarize raw Rust samples. All timing quantiles are across questions."""
from pathlib import Path
from statistics import median,mean
import math,sys,json,csv
root=Path(sys.argv[1])
def read(file):
    return [json.loads(s) for s in (root/(file+'.jsonl')).read_text().splitlines()]
def pct(a):
    return sorted(a)[math.ceil(len(a)*.95)-1]
def kib(x):
    return round(x/1024,2)
def ms(x):
    return round(x/1e6,4)
def need(c,msg):
    if not c:raise ValueError(msg)
start=read('startup')
base=read('baseline')
raw=read('cycles')
first=read('first')
heaps=read('allocations')
ids=[r['id'] for r in base]
need(len(set(ids))==12 and len(start)==21,'bad profile')
by={(d['id'],d['seed']):d for d in raw}
need(len(by)==len(raw)==1212 and all(r['verified'] for r in raw),'missing checks')
need(len(heaps)==252 and len(first)==12,'missing memory or first-call records')
for d in first:
    b=by[d['id'],0]
    need(all(b[k]==d[k] for k in ['id','params','question','rows','answer','work','attempts']),'cold mismatch')
for d in heaps:
    b=by[d['id'],d['seed']]
    need(b['attempts']==d['attempts'] and len(b['rows'])==d['rows'],'heap mismatch')
cols=['construct','parse','solve_remaining','answer','verify']
rows=[]
for i in [*ids,'ALL']:
    a=[d for d in raw if (d['id']==i or i=='ALL') and d['seed']>0]
    h=[d for d in heaps if (d['id']==i or i=='ALL') and d['seed']>0]
    cold=[d for d in first if d['id']==i or i=='ALL']
    if i!='ALL':
        need(sorted(r['seed'] for r in a)==list(range(1,101)),'time seeds')
        need(sorted(r['seed'] for r in h)==list(range(1,21)),'heap seeds')
    n=[r['attempts'] for r in a]
    wall=[d['total_ns'] for d in a]
    rec=dict(id=i,samples=len(a),different_questions=len({x['question'][0] for x in a}),
             attempts=sum(n),median_attempts=median(n),max_attempts=max(n),
             accepted_pct=round(len(n)/sum(n)*100,4),raw_us=round(median([d['raw_ns'] for d in base if d['id']==i or i=='ALL'])/1000,3),
             first_ms=ms(median([r['total_ns'] for r in cold])),
             median_ms=ms(median(wall)),p95_ms=ms(pct(wall)),mean_ms=ms(mean(wall)),
             fresh_solve_ms=ms(median([r['fresh_ns'] for r in a])),
             median_peak_kib=kib(median([d['extra_peak'] for d in h])),
             max_peak_kib=kib(max(d['extra_peak'] for d in h)),
             heap_traffic_kib=kib(median(sum(s[3] for s in d['phases']) for d in h)))
    for j,col in enumerate(cols):
        rec[col+'_us']=round(median(d['ns'][col] for d in a)/1000,2)
        rec[col+'_peak_kib']=kib(median(d['phases'][j][1] for d in h))
    rows.append(rec)
with (root/'profile.tsv').open('w',encoding='utf-8',newline='') as f:
    w=csv.DictWriter(f,rows[0].keys(),delimiter='\t',lineterminator='\n')
    w.writeheader()
    w.writerows(rows)
out=dict(warm=rows[-1],startup_ms=ms(median(r['load_ns'] for r in start)),
    startup_p95_ms=ms(pct([r['load_ns'] for r in start])),
    rss_after_load_kib=median([r['kib']['VmRSS'] for r in start]),
    rss_hwm_kib=max(r.get('kib',{}).get('VmHWM',0) for r in raw),
    rss_end_kib=raw[-1]['kib']['VmRSS'],
    heap_load_peak_kib=kib(heaps[0]['load'][1]),
    heap_load_live_kib=kib(heaps[0]['load'][2]),
    heap_warm_start_kib=kib(heaps[12]['phases'][0][0]),
    heap_final_start_kib=kib(heaps[-12]['phases'][0][0]),
    raw_total=len(raw),raw_attempts=sum(d["attempts"] for d in raw))
(root/'profile.json').write_text(json.dumps(out,indent=2)+'\n')
print(json.dumps(out))

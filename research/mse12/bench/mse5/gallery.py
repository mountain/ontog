"""Make a self-contained offline reader for the warm traces, without a live engine."""
import json
import sys
from pathlib import Path

home=Path(__file__).resolve().parents[2]
folder=home/'reports/mse5'
text=lambda p:p.read_text(encoding='utf-8')
cases=json.loads(text(home/'bench/cases.json'))
records=[r for r in map(json.loads,text(folder/'cycles.jsonl').splitlines()) if r['seed']]
meta=json.loads(text(folder/'profile.json'))
qs=home/'examples/questions/data'
data=home/'examples/queries/data'
families={}
for c in cases:
    id=c['id']
    stack=text(data/f'exercises/exercise-{id.lower()}-goals.stack')
    target=c['target']
    defn=next(data.glob('mse-*/'+target+'.*'))
    raw=text(defn)
    if raw.startswith('{relation:steps}'):
        raw=text(defn.parent/raw.splitlines()[2])
    families[id]=dict(stack=stack,plan=raw,target=target,roles=c['schema'],form=text(qs/f'mse-{id.lower()}.article'),
        reply=text(qs/f'replies/reply-{id.lower()}.article'),samples={})
for r in records:
    families[r['id']]['samples'][r['seed']]={k:r[k] for k in ['question','answer','params','rows','attempts','entered','total_ns','ns','fresh_ns','work','verified']}
assert len(families)==12 and all(len(c['samples'])==100 for c in families.values())
payload=json.dumps(dict(cases=families,stats=meta),ensure_ascii=False,separators=(',',':')).replace('<',r'\u003c')
Path(sys.argv[1]).write_text(text(Path(__file__).with_name('viewer.html.in')).replace('@@DATA@@',payload), encoding='utf8')

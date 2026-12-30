"""Read-only verification of the exported relations and both reference samplers."""
from pathlib import Path
from random import Random
from oracle import audit
import json,sys

root=Path(sys.argv[1])
report=json.loads(Path(sys.argv[2]).read_text())
top=report['bound']
reference=audit(root,top)
def load(name,header):
    entries=(root/"data"/name).read_text().strip().split("\n\n")
    assert entries[0]==header
    return [e.splitlines() for e in entries[1:]]
triples=load("factors.relation","{integer:n}｜{integer:d}｜{integer:q}")
assert len(triples)==reference['divisibility_true']==report['witnesses']
seen=set()
for row in triples:
    n,d,q=map(int,row)
    assert 1<=d<=n<=top and q>0 and d*q==n and (n,d) not in seen
    seen.add((n,d))
signed=load("opposites.relation","{integer:value}｜{integer:opposite}")
assert signed==[[str(x),str(-x)] for x in range(-top,top+1)]
prime=load("primality.relation","{integer:n}｜{bool:prime}")
stories=load("description.vocabulary","{word:zh}｜{word:en}")
def text(n,s):
    return [f'“{n} 是质数”的真值为'+('真' if s=='true' else '假')+'。',f'The statement “{n} is prime” is {s}.']
assert stories==[text(*r) for r in prime]
groups=load('bool.vocabulary','{word:zh}｜{word:en}')
bins=[]
for _,key in groups:
    items=load(f'{key}-integer.vocabulary','{word:zh}｜{word:en}')
    assert items==[[n,n] for n,x in prime if x==key]
    bins.append(items)
r=report['readback']
rng=Random(r["seed"])
assert sum(rng.choice(prime)[1]=='true' for _ in range(r['draws_per_view']))==r["number_first"]["true"]
rng=Random(r["seed"])
hits=0
for _ in range(r['draws_per_view']):
    rng.randrange(1)
    index=rng.randrange(len(groups))
    rng.choice(bins[index])
    hits+=groups[index][1]=='true'
assert hits==r["truth_first"]["true"]
print(f"Checked {len(triples)} products, {len(signed)} signed pairs, {len(stories)} bilingual statements and both seeded samples.")

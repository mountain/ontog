"""Pass an emitted progression directly to the existing finite engine.
The temporary deployment contains only OntoG programs plus the selected table.
"""
import json
from math import comb
from pathlib import Path
from shutil import copytree, copyfile
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
DEMO = ROOT / 'examples/domain'
BIN = ROOT / 'target/release'

def setup(home):
    for d in ['packages','examples/questions','examples/queries']:
        copytree(ROOT/d,home/d)
    copytree(DEMO/'input',home/'input')
    query=home/'examples/queries/data'
    copytree(DEMO/'queries',query/'continuation')
    (home/'mounts.schemeta').write_text((ROOT/'mounts.schemeta').read_text()+'\ninput\ninput\n')
    for n in ['outputs.schemeta','imports.schemeta']:
        with (query/n).open('a') as f:
            f.write('\n'+(DEMO/n).read_text().split('\n\n',1)[1])

def trial(home):
    setup(home)
    def emit(name,*args):
        p=home/name
        p.write_bytes(subprocess.check_output([BIN/'mse5',*args],cwd=ROOT))
        return p
    domain=emit('chord.domain','domain','C2')
    partners=emit('partner.progression','project',domain,'partner','points=20')
    middle=emit('middle.progression','intersect',partners,DEMO/'prefer.interval')
    selected=emit('selected.progression','intersect',middle,DEMO/'every-third.progression')
    points=emit('points.progression','project',domain,'points','partner=12')
    for p in (domain, partners, middle, selected, points):
        if p.read_bytes()!=(ROOT/'reports/domain'/p.name).read_bytes():
            raise ValueError(f'changed {p.name}')
    def solve(path,n,q='chord-choices'):
        copyfile(path,home/'input/selected.progression')
        subprocess.run([sys.executable,'-B',ROOT/'checks/pin.py',BIN/'ontog-wd1'],cwd=home,check=True)
        p=subprocess.run([BIN/'ontog-finite','run',q,'points='+str(n)],cwd=home,capture_output=True,text=True)
        if p.returncode:
            raise ValueError(p.stderr)
        parts=p.stdout.strip().split('\n\n')
        if parts[0]!='{integer:partner}｜{integer:ways}':
            raise ValueError(parts)
        return {'rows':[list(map(int,s.splitlines())) for s in parts[1:]],'stats':json.loads(p.stderr)}
    result = dict(middle=solve(middle,20), selected=solve(selected,20),
                  first=solve(partners,20,'first-chord'), all=solve(partners,20),
                  overflow=solve(emit('overflow.progression','project',domain,'partner','points=26'),26),
                  empty=solve(emit('empty.progression','project',domain,'partner','points=19'),19))
    def catalan(k):
        return comb(2*k,k)//(k+1)

    # The oracle alone expands the small check cases.
    for key, n, ps in [('middle',20,[6,8]),('selected',20,[8]),('all',20,range(4,20,2)),
                       ('first',20,[4]),('overflow',26,range(8,22,2)),('empty',19,[])]:
        expected = []
        for p in ps:
            ways = catalan((p-2)//2)*catalan((n-p)//2)
            if ways <= 9999:
                expected.append([p,ways])
        stats = result[key]['stats']
        if (result[key]['rows']!=expected or
            stats['visits'].get('numbers/partner-at.law',0)!=len(ps) or
            stats['laws'].get('numbers/catalan-combine.law',0)!=len(ps)):
            raise ValueError((key, result[key]))
    # Run the original solver for every *projected* support. This test is
    # exhaustive. Neither the sampler nor the .once consumer performs it.
    checked = {}
    for n in range(6,39,2):
        p=emit('current.progression','project',domain,'partner',f'points={n}')
        solved=solve(p,n)
        expected = []
        viable = 0
        for left in range(1,10):
            right = n//2-1-left
            if not 1 <= right <= 9:
                continue
            viable += 1
            ways = catalan(left)*catalan(right)
            if ways <= 9999:
                expected.append([2*left+2,ways])
        if solved['rows'] != expected or solved['stats']['laws'].get('numbers/partner-at.law',0)!=viable:
            raise ValueError((n,expected,solved))
        checked[n] = dict(candidates=viable, answers=solved['rows'])
    totals=(sum(row['candidates'] for row in checked.values()),
            sum(len(row['answers']) for row in checked.values()))
    if totals!=(81,53):
        raise ValueError(totals)
    result['exhaustive'] = checked
    return result

if __name__=='__main__':
    with TemporaryDirectory() as tmp:
        print(json.dumps(trial(Path(tmp)),indent=2,sort_keys=True))

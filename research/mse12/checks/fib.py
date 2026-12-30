"""Check early stops, goal stacks, the two question forms, changes and restarts."""
from contextlib import contextmanager
from pathlib import Path
from random import Random
from shutil import copytree,copyfile
from subprocess import run,check_call
from tempfile import TemporaryDirectory
import sys,json

bin = Path(sys.argv[1]).resolve()
evidence = Path('reports/fibonacci')
base = Path.cwd()
def invoke(*args, cwd=base, error=None):
    p=run([bin,*args],cwd=cwd,capture_output=True,timeout=30)
    if error:
        assert p.returncode==1 and not p.stdout and error.encode() in p.stderr, (args,p)
        return
    assert not p.returncode,(args,p.stderr)
    if args[0]=='pause':
        assert not p.stdout
        return
    return p.stdout,json.loads(p.stderr)
def query(name,*extra,cwd=base,limit=9999):
    return invoke('run',name,'limit='+str(limit),*extra,cwd=cwd)
def rows(t):
    return [tuple(map(int,r.splitlines())) for r in t.decode().strip().split("\n\n")[1:]]
@contextmanager
def change(p,old,new):
    original=p.read_text()
    assert original.count(old)==1
    try:
        p.write_text(original.replace(old,new))
        yield
    finally:
        p.write_text(original)

with TemporaryDirectory() as td:
    tmp=Path(td)
    other=tmp/'linear'
    check_call([sys.executable,'-B','checks/linear.py',other])
    for name in ['fibonacci','prime-terms','ranked-primes','sixth-prime','composite-at-prime']:
        table,trace=query(name)
        for root,folder in [(base,evidence),(other,evidence/'linear')]:
            result,stats=query(name,cwd=root)
            assert result==table==(folder/(name+'.relation')).read_bytes()
            assert stats==json.loads((folder/(name+'.json')).read_text())
    a=query('sixth-prime')
    b=query('composite-at-prime')
    assert a[1]['visits']['numbers/fibonacci.scan']==13
    assert a[1]['laws']['numbers/advance-pair.law']==12
    assert a[1]['visits']['numbers/ranked-primes.scan']==6
    assert a==query('sixth-prime',limit=233)
    assert b[1]['visits']['numbers/prime-index.collect']==8
    assert b[1]['visits']['numbers/first-factor.once']==1
    for lang,q,expected in [
        ('zh','斐波那契数列里的第六个素数是多少？',a),
        ('en','What is the sixth prime in the Fibonacci sequence?',a),
        ('zh','斐波那契数列里下标是素数但本身是合数的有哪些？',b),
        ('en','Which Fibonacci numbers are composite at prime indices?',b),
        ('zh','9999以内的斐波那契素数有哪些？',query('prime-terms')),
        ('en','Which Fibonacci primes are at most 1597?',query('prime-terms',limit=1597))]:
        assert invoke('ask',lang,q)==expected
    for k,term in enumerate([(3,2),(4,3),(5,5),(7,13),(11,89),(13,233),(17,1597),None],1):
        t=query('nth-prime','rank='+str(k))
        assert rows(t[0])==([term] if term else [])
        if term: assert t[1]['visits']['numbers/fibonacci.scan']==term[0]
        assert invoke('ask','zh',f'斐波那契数列里的第{k}个素数是多少？')==t
        assert invoke('ask','en',f'What is Fibonacci prime number {k}?')==t
    for invalid in ['10000','0999','-0']:
        invoke('ask','zh',invalid+'以内的斐波那契素数有哪些？',error='no exact')
    for n,expected in [(1,[]),(2,[]),(4,[(2,2)]),(25,[(5,5)]),(36,[(2,18)]),(97,[]),(9409,[(97,97)]),(9999,[(3,3333)])]:
        assert rows(invoke('run','first-factor',f'n={n}')[0])==expected
    for seed in range(24):
        got=invoke('sample','fibonacci',str(seed),'limit=1')
        assert rows(got[0])==[(Random(seed).choice([1,2]),1)]
    print('Rank 1..8, 22 bilingual forms, early stops, square boundary, two ones and 24 seeded positions verified.')

    for key,cut,name,answer in [('term',290,'sixth-prime',a),('factor',1950,'composite-at-prime',b)]:
        for step in [0,1,cut-1,cut,cut+1,100000]:
            dest=tmp/f'{key}-{step}'
            invoke('pause',dest,str(step),name,'limit=9999')
            assert invoke('resume',dest)==answer
            if step==cut:
                shipped=Path('examples/snapshots')/key
                assert {p.name:p.read_bytes() for p in dest.iterdir()}=={p.name:p.read_bytes() for p in shipped.iterdir()}
                reg=dest/'registers.map'
                deleted=next(part for part in reg.read_text().split('\n\n') if '\nfollowing\n' in part)
                with change(reg,'\n\n'+deleted,''):
                    invoke('resume',dest,error='partial scan state')
    print('12 independent restarts agree on answers and counters. Both incomplete pairs were rejected.')

    work=tmp/'variations'
    work.mkdir()
    copyfile('mounts.schemeta',work/'mounts.schemeta')
    for part in ['examples/questions','examples/queries','packages']:
        copytree(part,work/part)
    f=work/'examples/queries/data/fibonacci'
    with change(f/'initial-pair.relation','\n1\n1\n','\n1\n3\n'):
        assert rows(query('fibonacci',cwd=work,limit=30)[0])==[(1,1),(2,3),(3,4),(4,7),(5,11),(6,18),(7,29)]
    with change(f/'six.relation','\n6\n','\n7\n'):
        assert rows(query('sixth-prime',cwd=work)[0])==[(17,1597)]
    with change(f/'fibonacci.scan','{integer:sum}','{integer:unknown}'):
        invoke('run','fibonacci','limit=5',cwd=work,error='undeclared next field')
    with change(f/'fibonacci.scan','｜{integer:sum}',''):
        invoke('run','fibonacci','limit=5',cwd=work,error='invalid scan declaration')
    # Two valid filters commute on results. The stack chooses the cheaper order.
    with change(f/'counterexamples.stack','first-factor\n\nprime-index','prime-index\n\nfirst-factor'):
        x,stats=query('composite-at-prime',cwd=work)
        assert x==b[0]
        assert stats['visits']['numbers/first-factor.once']>1
        print('Swapping stack goals preserves the answer and changes successful factor witnesses from 1 to',
              stats['visits']['numbers/first-factor.once'])
    # Scan a list of goals in the opposite physical order using the identical compose graph.
    p=f/'counterexamples.stack'
    (f/'ordered.list').write_text(p.read_text().split('\n\n')[0]+'\n\nfibonacci\n\nprime-index\n\nfirst-factor\n')
    with change(f/'composite-at-prime.collect','counterexamples.stack','ordered.list'):
        assert query('composite-at-prime',cwd=work)==b
    print('One executable accepted a Lucas seed, a different ordinal, and the equivalent list of steps.')

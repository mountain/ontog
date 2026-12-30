"""Use a single binary. Every variation below changes only ordinary deployment data."""
import json, subprocess, tempfile, shutil
from pathlib import Path

if not __debug__: raise SystemExit('Use Python without -O')
def ask(verb,name,*args,error=None,space='examples'):
    proc=subprocess.run(['target/release/examples/query',str(root),space,verb,name,*map(str,args)],
                        text=True,capture_output=True,timeout=12)
    if error:
        assert proc.returncode and error in proc.stderr,proc
        return error
    assert not proc.returncode, proc.stderr
    return json.loads(proc.stdout)

def write(file,text):
    (root/file).write_text(text)

def change(file,old,new):
    t=(root/file).read_text()
    assert t.count(old)==1, old
    write(file,t.replace(old,new))

results={}
with tempfile.TemporaryDirectory() as tmp:
    root=shutil.copytree('target/deployment',Path(tmp)/'repeat')
    # All three computed relations still work when their truth data are absent.
    for name in ['number/listed','geo/geo-pairs','ward/ward-truth']:
        (root/'data'/(name+'.relation')).unlink()
    for name,n in [('divisors',24),('geo-derived',9),('ward-answers',11)]:
        r=ask('members',name)
        assert len(r['output']['rows'])==n
        results[name]=r
    # Cover a wider domain with the same three scalar inputs. Membership
    # and the first witness touch a single candidate. No giant result dump.
    results['bounds']=[]
    for upper in [360,10_000,1_000_000,1_000_000_000]:
        write('data/number/bounds.relation','{integer:lower}｜{integer:upper}｜{integer:n}\n\n1\n%d\n%d\n'%(upper,upper))
        hit=ask('member','divisors','d',upper)
        miss=ask('member','divisors','d',upper-1)
        first=ask('exists','divisors')
        draw=ask('sample','trials',42)
        assert hit['output'] and not miss['output'] and first['output']
        assert all(x['guards']==x['positions']==1 for x in (hit,miss,first))
        assert draw['positions']==draw['guards']==0
        results['bounds'].append(dict(upper=upper,hit=hit,miss=miss,first=first,draw=draw))
    change('data/geo/geo-provinces.relation','\nanhui\n安徽\nAnhui\n','\n')
    assert len(ask('members','geo-derived')['output']['rows'])==6
    results['geo-without-anhui']=ask('members','geo-homonyms')['output']['rows']
    assert results['geo-without-anhui']==[['jiangsu','jiangsu-suzhou']]
    change('data/ward/ward-disfavoured.relation','true\nhigher\neasier','true\nlower\neasier')
    results['ward-inverted']=ask('members','ward-answers')['output']['rows']
    assert results['ward-inverted'][0]==['day','Xiao Zhang']
    assert ['night-cover','Xiao Zhang'] in results['ward-inverted']

    # Second deployment, no inherited math, W1, application catalog or dictionaries.
    root=Path(tmp)/'small'
    (root/'data').mkdir(parents=True)
    shutil.copytree('packages/set/finite/data',root/'ops')
    write('mounts.schemeta','{namespace:space}｜{directory:root}\n\nset/finite\nops\n\nother\ndata\n')
    write('data/imports.schemeta','{name:local}｜{name:source}\n\nops\nset/finite/readings.schemeta\n')
    write('data/sets.schemeta','{schemeta:readings}｜{schemeta:plans}｜{schemeta:sampling}\n\nops\nindex\ndraws\n')
    write('data/index.schemeta','{schemeta:plan}\n\nqueries\n')
    write('data/draws.schemeta','{sampler:name}｜{relation:accept}｜{relation:steps}\n')
    write('data/left.relation','{item:x}｜{color:y}\n\na\nred\n\na\nred\n\nb\nblue\n\nc\nblue\n')
    write('data/right.relation','{color:y}｜{item:x}\n\nblue\nb\n\nred\na\n\nred\na\n')
    write('data/empty.relation','{color:y}｜{item:x}\n')
    head='{relation:result}｜{relation:reading}｜{relation:source}｜{template:argument}\n\n'
    queries='both\nintersect\nleft\nright\n\ncolors\nproject\nboth\n{color:y}\n\nnothing\nintersect\nleft\nempty\n'
    write('data/queries.schemeta',head+queries)
    def probe(name='both',**kw):
        return ask('occurrences',name,space='other',**kw)
    assert probe()['output']['rows']==[['a','red'],['b','blue']]
    assert probe('colors')['output']['rows']==[['red'],['blue']]
    assert probe('nothing')['output']['rows']==[]
    assert ask('sample','nothing',17,space='other')['output'] is None
    change('ops/readings.schemeta','intersect\nexists\nsame\nfirst','intersect\nexists\nsame\nall')
    results['preserve-left-occurrences']=probe()['output']['rows']
    assert results['preserve-left-occurrences']==[['a','red'],['a','red'],['b','blue']]
    change('ops/readings.schemeta','intersect\nexists\nsame\nall','intersect\nabsent\nsame\nfirst')
    results['difference-instead']=probe()['output']['rows']
    assert results['difference-instead']==[['c','blue']]
    for body,err in [('both\nintersect\nboth\nright','recursive'),('both\nintersect\nleft\ncolors\n\ncolors\nproject\nright\n{color:y}','equal typed columns'),('both\njoin\nleft\nright\n\nboth\njoin\nleft\nright','duplicate definition'),('both\nproject\nleft\n{item:y}','type mismatch'),('both\nproject\nleft\n{color:z}','missing projection')]:
        write('data/queries.schemeta',head+body+'\n')
        results[err]=probe(error=err)
    write('data/queries.schemeta',head+'both\njoin\nleft\nright\n')
    write('data/right.relation','{color:z}\n\nblue\n')
    results['product']=probe(error='unkeyed product')
print(json.dumps(results,ensure_ascii=False,indent=2))

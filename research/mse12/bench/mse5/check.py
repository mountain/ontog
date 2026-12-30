"""Independent positive and negative tests of the public CLI, including view changes."""
from collections import Counter
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'bench'))
from check_sampling import CASES, QUESTIONS, render, table
from oracle import expected

EXE=ROOT/'target/release/mse5'
counters=Counter()
def require(x,msg):
    if not x:
        raise AssertionError(msg)
def cli(*args,err=None,root=ROOT):
    p=subprocess.run([EXE,*map(str,args)],encoding="utf-8",capture_output=True,
                     cwd=root,timeout=20,env={k:v for k,v in os.environ.items() if k!='ONTOG_ROOT'})
    if err is not None:
        require(p.returncode and err in p.stderr and not p.stdout,(args,p))
        return
    require(p.returncode==0,(args,p.stderr))
    return json.loads(p.stdout)
def claim(tag,q,a,truth,kind):
    actual=cli('verify',tag,q,a)
    require(actual is truth,(tag,q,a,actual,kind))
    counters[kind]+=1
def input_text(tag,params):
    return render(table(QUESTIONS/f'mse-{tag.lower()}.article')[0],params)
def output_text(tag,params,rows):
    spec=CASES[tag]
    reply=table(QUESTIONS/'replies'/f'reply-{tag.lower()}.article')[0]
    pairs=[render(reply,params|dict(zip(spec['schema'],r,strict=True))) for r in rows]
    return ['\n'.join(lines) for lines in zip(*pairs)]
def checklist():
    for tag,c in CASES.items():
        for j,params in enumerate([c['params'],*c['variants']]):
            q=input_text(tag,params)
            rows=[list(r) for r in expected(tag,params)]
            if rows:
                a=output_text(tag,params,rows)
                bad=[r[:] for r in rows]
                bad[-1][-1]=bad[-1][-1]%9999+1
                wrong=output_text(tag,params,bad)
            for k,lang in enumerate(['zh','en']):
                require(cli('parse',lang,q[k])==dict(id=tag,params=params),('parse',tag,params))
                counters['parse']+=1
                if not rows:
                    cli('ask',lang,q[k],err='no solution')
                    counters['empty']+=1
                    fake=output_text(tag,params,[[1]*len(c['schema'])])
                    claim(lang,q[k],fake[k],False,'false_empty')
                    continue
                got=cli('ask',lang,q[k])
                require(got==dict(id=tag,params=params,rows=rows,answer=a),('answer',tag,params,got))
                counters['solved_and_rendered']+=1
                claim(lang,q[k],a[k],True,'true')
                claim(lang,q[k],wrong[k],False,'false_value')
                if j==0:
                    prior=params.copy()
                    key=next(iter(prior))
                    prior[key]-=1
                    claim(lang,q[k],output_text(tag,prior,rows)[k],False,'false_input')
                    claim(lang,q[k],a[k]+'\n'+a[k].splitlines()[0],False,'false_duplicate')
                    claim(lang,q[k],a[k]+'!',False,'false_malformed')
                if len(rows)>1:
                    claim(lang,q[k],output_text(tag,params,rows[:-1])[k],False,'false_missing')
                    claim(lang,q[k],output_text(tag,params,rows[::-1])[k],True,'true_unordered')
                    claim(lang,q[k],output_text(tag,params,rows+[bad[-1]])[k],False,'false_extra')
            if not j:
                require(cli('verify','both',*q,a[0],wrong[1]) is False,('bilingual answer',tag))
                counters['false_bilingual']+=1
                q2=input_text(tag,c['variants'][0])
                cli('verify','both',q[0],q2[1],*a,err='no exact')
                counters['conflicting_question']+=1
    swapped=output_text('C2',{'points':24,'partner':10},[[7,4,429,14,6006]])
    for k,lang in enumerate(('zh','en')):
        claim(lang,input_text('C2',{'points':24,'partner':10})[k],swapped[k],False,'false_sides')
    cli('draw','C2',0,3085,err='budget exhausted')
    hit=cli('draw','C2',0,3086)
    require(hit['attempts']==3086 and hit['params']=={'points':10,'partner':4},'draw boundary')
    cli('draw','C1',0,0,err='budget exhausted')
    cli('parse','zh','请随便出一道题',err='no exact')
    cli('ask','en',input_text('C1',{'keys':10})[1],err='no solution')
    # Both sides have a whole number of pairs but their product exceeds 9999.
    cli('ask','zh',input_text('C2',{'points':38,'partner':20})[0],err='no solution')
    # Data-only changes in a disposable, unpinned deployment.
    with tempfile.TemporaryDirectory() as d:
        root=Path(d)
        shutil.copyfile(ROOT/'mounts.schemeta',root/'mounts.schemeta')
        for path in ('examples/queries','examples/questions','packages'):
            shutil.copytree(ROOT/path,root/path)
        guard=root/'examples/queries/data/eligibility/allow-keys.law'
        guard.write_text(guard.read_text().replace('≤ 9','≤ 4'))
        cli('ask','en',input_text('C1',{'keys':5})[1],err='no solution',root=root)
        record=cli('generate','C1',0,root=root)
        require(1<=record['params']['keys']<=4 and record['attempts']>1 and record['verified'],'guard change')
        registry=root/'examples/questions/data/exercises.relation'
        registry.write_text(registry.read_text().replace('reply-p3\nall','reply-p3\none'))
        # With the one-row policy an entire tie must be rejected, never truncated.
        cli('ask','zh',input_text('P3',{'limit':14})[0],err='expected one solution',root=root)
        form=root/'examples/questions/data/replies/reply-c1.article'
        form.write_text(form.read_text().replace('is {integer:ways}.','is known.'))
        cli('load',err='Unpaired slots',root=root)
    print(json.dumps(dict(counters),sort_keys=True))
    print('Budget, unsupported, over-limit, eligibility, cardinality and bilingual schema checks passed.')
if __name__=='__main__':
    checklist()

"""Change only scope rows, selector columns and precedence. Use the same binary."""
import json
from pathlib import Path
from shutil import copytree
import subprocess
from tempfile import TemporaryDirectory

root=Path(__file__).resolve().parents[1]
exe=root/'target/release/examples/shifts'
question='小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。'
scenes=['day-1','night-1','day-2','night-2','day-3','night-3','other-day']
li, zhang = ['Xiao Li'], ['Xiao Zhang']

def run(name, changes, reject=None):
    with TemporaryDirectory() as tmp:
        folder=Path(tmp)
        scene=copytree(root/'target/scene',folder/'target/scene')
        for filename,old,new in changes:
            f=scene/'examples/queries/data'/filename
            text=f.read_text()
            assert text.count(old)==1, (filename,old)
            f.write_text(text.replace(old,new))
        log=(root/'examples/scope-edits.relation').read_text()
        if name=='narrow-license':
            log=log.replace('day-policy\ndays\n','day-policy\nday-2\n')
        edits=folder/'edits.relation'
        edits.write_text(log)
        p=subprocess.run([exe,'zh',question,edits,*scenes],
                         cwd=folder,capture_output=True,text=True,timeout=20)
        if reject:
            assert p.returncode and reject in p.stderr, p
            return dict(control=name,rejected=reject)
        if p.returncode:
            raise ValueError(p.stderr)
        states=list(map(json.loads,p.stdout.splitlines()))
        assert len(states)==11
        def snapshots(i):
            return [states[i]['scenes'][s]['conclusion'] for s in scenes]
        assert snapshots(0)==snapshots(-1)
        row=dict(control=name,initial=snapshots(0),cover=states[4]['scenes']['night-2']['status'],
                 date_edit=states[7]['invalidated'],day_rule=states[9]['invalidated'])
        if name=='original':
            assert row['initial']==[li,[],li,[],li,[],[]]
            assert snapshots(1)[2]==zhang and snapshots(2)==snapshots(0)
            assert [snapshots(i)[3] for i in range(3,7)]==[li,zhang,li,[]]
            assert row['date_edit']==['day-2','night-2']
            assert row['day_rule']==['day-1','day-2','day-3']
            facts=lambda i: states[i]['scenes']['night-2']['explanation']
            assert facts(3)==facts(5)
            assert any(r['premise']=='displaced' and r['basis']=='normal' for r in facts(4))
            assert any(r['premise']=='by-duty' and r['basis']=='temp-night' for r in facts(4))
            assert states[7]['scenes']['day-2']['changed'] and not states[7]['scenes']['night-2']['changed']
            assert sum(v['reused'] for s in states[1:] for v in s['scenes'].values())==54
            assert sum(v['changed'] for s in states[1:] for v in s['scenes'].values())==14
            assert {r['basis'] for r in facts(7) if r['premise']=='exceptions'}=={'night-policy','training'}
            assert facts(0)==facts(6)==facts(8)
            for day in scenes[:6:2]:
                proof=lambda i: states[i]['scenes'][day]['explanation']
                assert proof(0)==proof(10)
                if day=='day-2':
                    assert proof(0)==proof(2)==proof(8)
        elif name=='global-shift':
            assert row['initial'][-1]==li and 'other-day' in row['day_rule']
        elif name=='move-date':
            assert row['date_edit']==['day-3','night-3']
        elif name=='no-override':
            assert row['cover']=='infeasible' and snapshots(5)[3]==li
        elif name=='narrow-license':
            assert row['initial']==[[],[],li,[],[],[],[]]
            assert row['day_rule']==['day-2']
        return row

result=[run('original',[]),
        run('global-shift',[('extents.schemeta','shifts\nscope\n{hospital:hospital}｜','shifts\nscope\n')]),
        run('move-date',[('dates.relation','2026-12-29','2026-12-30')]),
        run('no-override',[('overrides.relation','cover\nregular\n','')]),
        run('narrow-license',[('schedule.map','days\nskill','day-2\nskill')]),
        run('malformed-key',[('extents.schemeta','{hospital:hospital}\n\nshifts','{hospital:typo}\n\nshifts')],'unknown scope coordinate'),
        run('duplicate-coordinate',[('calendar.relation','other-day\nwest','other-day\ncentral')],'duplicate exact coordinates')]
print(json.dumps(result,indent=2))

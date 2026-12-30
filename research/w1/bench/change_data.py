"""Falsification tests on temporary, data-only variants of the same deployment."""
from pathlib import Path
from tempfile import TemporaryDirectory
from shutil import copytree
import subprocess, json

root = Path(__file__).resolve().parents[1]
exe = root / 'target/release/ontog-w1'
text = '小张是比小李更好的外科医生，所以 _ 总是得到更容易处理的医疗案例。'

def trial(tag, change, expected, reject=False):
    with TemporaryDirectory() as d:
        base = Path(d)
        scene = copytree(root/'target/scene', base/'target/scene')
        data = scene/'examples/queries/data'
        change(data)
        p = subprocess.run([exe, 'ward', 'zh', text, root/'examples/revisions.relation',
                            'proofs', 'worlds', 'explain'], cwd=base, text=True, capture_output=True)
        if reject:
            assert p.returncode and 'cyclic' in p.stderr, p
            return {'control':tag, 'rejected':True}
        assert p.returncode==0, p.stderr
        steps=[json.loads(line)['relations'] for line in p.stdout.splitlines()]
        names=[[row['answer'] for row in step['conclusion']] for step in steps]
        assert names==expected,(tag,names)
        if tag=='only-one-feasible':
            for step in steps:
                premises = [e['premise'] for e in step['explain']]
                assert 'default-witness' not in premises
                assert ('by-feasibility' in premises) == bool(step['conclusion'])
        if tag=='repeated-proof':
            assert len(steps[0]['proofs'])==2 and len(steps[0]['answers'])==1
        return {'control':tag,'conclusions':names,'worlds':len(steps[0]['worlds'])}

def edit(data, file, old, new):
    p=data/file
    s=p.read_text()
    assert old in s
    p.write_text(s.replace(old,new))

def repeat(data):
    p=data/'perspective.relation'
    p.write_text(p.read_text()+'\nb\nabove\nlower\nhigher\n')

def minimum(data):
    (data/'best.maximum').rename(data/'best.minimum')

li,zh=['Xiao Li'],['Xiao Zhang']
normal=[li,[],zh,[],li]
out=[
    trial('alternate-defeater',lambda d:edit(d,'defeats.relation','rotation','meeting'),[li,li,zh,li,li]),
    trial('minimum-reading',minimum,[zh,[],zh,[],zh]),
    trial('only-one-feasible',lambda d:edit(d,'contexts.relation','both-qualified','threshold'),[li,li,[],li,li]),
    trial('repeated-proof',repeat,normal),
    trial('negative-cycle',lambda d:edit(d,'dependencies.schemeta','without\nworlds\nviolations','without\nworlds\nsurvivors'),None,True)
]
print(json.dumps(out,indent=2))

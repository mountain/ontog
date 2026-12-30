"""One unchanged binary, including policy changes that must fail closed."""
from pathlib import Path
import json
import shutil
import tempfile
import subprocess

from reference import require

def check():
    with tempfile.TemporaryDirectory() as tmp:
        root=shutil.copytree('target/deployment',Path(tmp)/"input")
        cfg=root/'data/lifetimes.relation'
        policy=root/'data/lifecycle.schemeta'
        profile=policy.read_text()
        original=cfg.read_text()
        pins=root/'data/landmarks.relation'
        def query(command='why',name='tiny',reject=False):
            p=subprocess.run(["target/release/examples/stream",root,"../m06/examples/regroup.mm",command,name],
                             capture_output=True,text=True,timeout=15)
            if reject:
                require(p.returncode==1 and "InvalidData" in p.stderr,p.stderr)
                return
            require(p.returncode==0,p.stderr)
            return json.loads(p.stdout)

        base=query()
        require(base['replayed'] and base['retained_graphs']==0,'not released')
        require(not query('deps')['dependencies']['replayed'],'lost dependency index')
        cfg.write_text(original.replace('dependencies\ndatabase','dependencies\ntheorem'))
        require(query('deps')['dependencies']['replayed'],'dependency release ineffective')
        require(query()['relations']==base['relations'],'lost detail on restore')
        pins.write_text(pins.read_text()+'\ntiny\n')
        fast=query()
        require(fast['retained_graphs']==1 and not fast['replayed'] and query(name='test')['replayed'],'pin leaked')
        require(not query('deps')['dependencies']['replayed'],'retained graph not used')
        require(fast['relations']==base['relations'],'different pinned proof')
        cfg.write_text(original.replace('proof-graph\ntheorem','proof-graph\ndatabase'))
        require(query()['retained_graphs']==2,'retain all ineffective')
        for k in ('assertion','proof-source'):
            cfg.write_text(original.replace(k+'\ndatabase',k+'\ntheorem'))
            query(reject=True)
        for k in ('stack','saved-steps'):
            cfg.write_text(original.replace(k+'\ntheorem',k+'\ndatabase'))
            query(reject=True)
        cfg.write_text(original+'\nstack\ntheorem\n')
        query(reject=True)
        cfg.write_text(original.replace('proof-graph\ntheorem',''))
        query(reject=True)
        cfg.write_text(original)
        policy.write_text(profile.replace('released','retained'))
        query(reject=True)
        policy.write_text(profile.replace('origin','direct-support'))
        query(reject=True)
        print("Retention, dependency release, pin isolation, exact restoration and eight invalid policy checks passed.")

if __name__=='__main__':check()

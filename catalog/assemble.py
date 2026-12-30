"""Assemble readable v0.0.2 source modules or stage the original Rust hosts.

The sources/ tree is the editable edition. Importing the split edition is an
explicit operation into a new directory. A replay never rebuilds sources/.
"""
from pathlib import Path
from shutil import copyfile, copytree
from subprocess import run
from tempfile import TemporaryDirectory
import argparse
import os

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
SOURCES = HERE / 'sources'
PROJECTS = ('mse12','w1','l1',*(f'm0{i}' for i in range(1,8)))
MANIFESTS = {'mounts.schemeta','libraries.schemeta','imports.schemeta'}
REPORTS = Path('research/mse12/reports/mse/relations')
EXPORTS = {REPORTS / f'{s}{i}.relation' for s in 'PCDL' for i in (1,2,3)}
KINDS = set('relation schemeta collect law stack vocabulary article map interval exists predicate maximum scan list once count progression first null set minimum length last head domain construction example issue worksheet'.split())


def inputs():
    for d in [Path('wd1/profile'), *(Path('research')/k for k in PROJECTS)]:
        for parent, dirs, files in os.walk(ROOT / d):
            dirs[:]=sorted(k for k in dirs if k not in ('target','.git','__pycache__'))
            for f in sorted(files):
                path=Path(parent)/f
                if path.suffix[1:] in KINDS:
                    yield path.relative_to(ROOT)


def module(path):
    parent=path.parent
    if parent.name=='data':
        name=parent.parent.name
    elif parent.name.startswith('mse-'):
        name={'mse-C':'catalan','mse-D':'partitions','mse-P':'primes','mse-L':'lucas'}[parent.name]
    elif parent.name=='relations' and parent.parent.name=='mse':
        name='expected'
    else:
        name=parent.name
    return parent/(name.lower()+'.ontog')


def normalized(p):
    return p.with_name(p.name.lower()) if p in EXPORTS else p


def category(p):
    if p.name in MANIFESTS: return 'manifest'
    if p.is_relative_to('research/mse12/reports'): return 'expected'
    if p.is_relative_to('research/mse12/baseline'): return 'baseline'
    if p.is_relative_to('research/mse12/spec'): return 'conformance'
    if p.is_relative_to('research/mse12/examples/snapshots'): return 'checkpoint'
    if p.is_relative_to('research/mse12/bench'): return 'control'
    if 'packages' in p.parts or p.is_relative_to('wd1'): return 'library'
    return 'program'


def import_split(layout,dst):
    with TemporaryDirectory() as temp:
        tmp=Path(temp)
        for p in inputs():
            dest=tmp/normalized(p)
            dest.parent.mkdir(exist_ok=True,parents=True)
            if dest.exists(): raise ValueError(f'duplicate {dest}')
            copyfile(ROOT/p,dest)
        run([layout,'pack',tmp,dst],check=True)
    # Keep namespace boundaries (in particular, identically named imports).
    for path in sorted(dst.rglob('*.ontog')):
        rel=path.relative_to(dst)
        new=dst/module(rel)
        if new!=path:
            if new.exists():raise ValueError(f'duplicate {new}')
            path.rename(new)


def expand(layout,dst):
    run([layout,'expand',SOURCES,dst],check=True)
    # Only these 12 historical result filenames used uppercase. None is a
    # module export or an input to the evaluator.
    for p in sorted(EXPORTS):
        (dst/normalized(p)).rename(dst/p)


def audit(layout):
    from collections import Counter
    with TemporaryDirectory() as temp:
        dst=Path(temp)/'split'
        expand(layout,dst)
        expected=set(inputs())
        got={p.relative_to(dst) for p in dst.rglob('*') if p.is_file()}
        if expected!=got:raise ValueError(f'difference in inventory: {sorted(expected^got)}')
        for p in sorted(expected):
            if (ROOT/p).read_bytes()!=(dst/p).read_bytes():
                raise ValueError(f'body changed: {p}')
        print('Exact split files:',len(got),dict(sorted(Counter(map(category,expected)).items())))
        print('Modules:',len(list(SOURCES.rglob('*.ontog'))))


def host_files():
    # Supply code and raw test inputs only. Every split definition used by
    # include_str!, the mount builders and the individual hosts comes from expand.
    yield from map(Path,['Cargo.toml','Cargo.lock','geometry/gallery.html','research/mse12/checks/cases.sh'])
    for d in ['core','src','geometry','wd1','catalog/history/number-host',*('research/'+k for k in PROJECTS)]:
        for parent,dirs,files in os.walk(ROOT/d):
            dirs[:]=sorted(k for k in dirs if k not in ('target','.git','__pycache__','vendor'))
            for f in sorted(files):
                p=(Path(parent)/f).relative_to(ROOT)
                if p.suffix in {'.rs','.mm','.py'} or p.name in ('Cargo.toml','Cargo.lock','cases.json','reference.sha256','NOTICE'):
                    yield p


def assemble(layout,project):
    expand(layout,project)
    for rel in host_files():
        out=project/rel
        out.parent.mkdir(parents=True,exist_ok=True)
        if out.exists():raise ValueError(f'overlap {rel}')
        copyfile(ROOT/rel,out)
    for name in PROJECTS:
        script=project/'research'/name/'stage.py'
        if script.exists():run(['python3','-B',script],check=True)
    # These programs and the built-in I/O contracts are already native modules.
    d=ROOT/'research/ontog-kind'
    for rel in ['Cargo.toml','Cargo.lock','check.sh','preview.py','src','tests','profile','examples']:
        orig=d/rel
        out=project/'research/ontog-kind'/rel
        out.parent.mkdir(exist_ok=True,parents=True)
        if orig.is_dir():copytree(orig,out)
        else:copyfile(orig,out)


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('op',choices=('import','audit','expand','prepare'))
    p.add_argument('destination',type=Path,nargs='?')
    p.add_argument('--layout',type=Path,default=ROOT/'target/catalog/layout')
    args=p.parse_args()
    if args.op=='audit':audit(args.layout.resolve())
    elif args.destination is None:p.error('a new destination is required')
    else:
        {'import':import_split,'prepare':assemble,'expand':expand}[args.op](args.layout.resolve(),args.destination.resolve())

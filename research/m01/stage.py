"""Build a local WD1 deployment from three immutable source directories."""
from pathlib import Path
from shutil import copytree,copyfile,rmtree
base=Path(__file__).resolve().parent
dst=base/'target/deployment'
if dst.exists():
    rmtree(dst)
copytree(base/'data',dst/'data')
copytree(base/'packages/substitution/data',dst/'rules')
copytree(base.parent/'l1/packages/set/finite/data',dst/'sets')
copyfile(base/'mounts.schemeta',dst/'mounts.schemeta')

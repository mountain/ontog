"""Create a disposable control deployment. Change the source of trial divisors only."""
from pathlib import Path
from shutil import copyfile,copytree
import sys
root=Path(sys.argv[1])
root.mkdir(parents=True)
copyfile("mounts.schemeta",root/"mounts.schemeta")
for p in ["packages","examples/questions","examples/queries"]:
    copytree(p,root/p)
p=root/"examples/queries/data/fibonacci/small-pairs.collect"
text=p.read_text()
assert text.count("\nsmall-candidates\n")==1
p.write_text(text.replace("\nsmall-candidates\n","\ntrials\n"))

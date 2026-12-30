"""The mounted declarations are used at load, on save and on restore."""
from pathlib import Path
from tempfile import TemporaryDirectory
from shutil import copyfile, copytree
from subprocess import run
import sys

if not __debug__ or len(sys.argv)!=2:
    raise SystemExit("usage: python3 -B packages/primitives/tests/check.py BINARY")
binary=Path(sys.argv[1]).resolve()
with TemporaryDirectory() as temp:
    root=Path(temp)
    copyfile("mounts.schemeta",root/"mounts.schemeta")
    for d in ["packages","examples/questions","examples/queries"]:
        copytree(d,root/d)
    p=root/"packages/primitives/data"
    q=root/"examples/queries/data"
    def invoke(*args, error=None):
        result=run([binary,*map(str,args)],cwd=root,capture_output=True,text=True,timeout=15)
        if error:
            assert result.returncode==1 and not result.stdout and error in result.stderr,(args,result)
        else:
            assert result.returncode==0,(args,result)
        return result.stdout

    # Place key second. A column position is not an identity.
    colors=q/"colors.map"
    colors.write_text("{text:value}｜{text:key}\n\n蓝\nblue\n\n红\nred\n")
    with (q/"outputs.schemeta").open("a") as f:
        f.write("\ncolors\n{text:key}\n{text:value}\n")
    assert invoke("run","colors","key=blue")=="{text:value}\n\n蓝\n"
    assert invoke("run","colors","key=green")=="{text:value}\n"
    colors.write_text(colors.read_text().replace("text:key","text:alias"))
    invoke("run","items.list","batch=1",error="incompatible structure")
    colors.write_text(colors.read_text().replace("text:alias","text:key"))
    invoke("run","items","batch=1",error="ambiguous")
    assert invoke("run","items.list","batch=1").split()[1:]==["12","7","12","9"]
    assert invoke("run","items.set","batch=1").split()[1:]==["12","7","9"]
    assert invoke("run","items.stack","batch=1").split()[1:]==["9","12","7","12"]
    # A result list is instantiated with the query's own columns, even for tuples.
    state=root/"state"
    invoke("pause",state,2,"pairs","n=360")
    assert (state/"results.list").read_text().splitlines()[0]=="{integer:n}｜{integer:d}｜{integer:q}"
    # The header of a live task must really be sourced from the package.
    tasks=p/"tasks.stack"
    original=tasks.read_text()
    tasks.write_text(original.replace("{task:id}","{frame:id}"))
    invoke("pause",root/"new",1,"divisors","n=360")
    assert (root/"new/tasks.stack").read_text().startswith("{frame:id}")
    invoke("resume",state,error="different deployment")
    tasks.write_text(original)
    assert invoke("resume",state)==invoke("run","pairs","n=360")
    for filename, old, new, error in [
        ("tasks.stack","task:id","task:not-id","invalid primitive"),
        ("keys.schemeta","\nbindings.map\nrole\n","\n","invalid primitive"),
        ("keys.schemeta","\nreturns.map\nchild\n","\nreturns.map\nreader\n","invalid primitive"),
        ("keys.schemeta","\nbindings.map\nrole\n","\nbindings.map\nid\n","repeated key role"),
        ("keys.schemeta","\nregisters.map\nrole\n","\nregisters.map\nbogus\n","missing key role"),
        ("results.list","template:columns","template:unbound","invalid primitive"),
    ]:
        file=p/filename
        text=file.read_text()
        assert old in text
        file.write_text(text.replace(old,new,1))
        invoke("run","divisors","n=360",error=error)
        file.write_text(text)
    for a,b in [("tasks.stack","tasks.list"),("results.list","results.set")]:
        (p/a).rename(p/b)
        invoke("run","divisors","n=360",error="invalid primitive")
        (p/b).rename(p/a)
    print("Primitives, same-stem resolution, default named key, result projection, live header, eight invalid contracts and pin mismatch verified.")

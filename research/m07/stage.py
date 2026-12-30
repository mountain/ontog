"""Mount the original profiles and proof lifecycle policies."""
from pathlib import Path
from shutil import copyfile, copytree, rmtree

base = Path(__file__).resolve().parent
dst = base / "target/deployment"
src = base.parent
if dst.exists():
    rmtree(dst)
for source, target in [
    (base / "data", "data"),
    (src / "m05/packages/expression/data", "expressions"),
    (src / "m06/packages/interval/data", "intervals"),
    (base / "packages/lifecycle/data", "lifecycle"),
    (src / "m04/packages/sharing/data","sharing"),
    (src / "m03/packages/source/data", "visibility"),
    (src / "m02/packages/assertion/data", "application"),
    (src / "m01/packages/substitution/data", "rules"),
    (src / "l1/packages/set/finite/data", "sets"),
    (src / "mse12/packages/primitives/data", "primitives"),
    (src / "mse12/packages/structure/data", "structure"),
]:
    copytree(source, dst / target)
copyfile(base / "mounts.schemeta", dst / "mounts.schemeta")
(dst / "proof").mkdir()
for name in ["empty.stack", "imports.schemeta", "keys.schemeta", "substitution.map"]:
    copyfile(src / "m02/proof" / name, dst / "proof" / name)
for name in ("sets", "sampling", "application", "substitution"):
    copyfile(src / f"m02/data/{name}.schemeta", dst / f"data/{name}.schemeta")
for name in ("types constants declarations patterns images bindings applications restrictions "
             "contexts active draws assertions distinctness proofs proposals").split():
    path = Path(f"data/{name}.relation")
    header = (src / "m02" / path).read_text().splitlines()[0]
    (dst / path).write_text(header + "\n")

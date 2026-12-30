"""Mount the existing finite, substitution, structure and primitive packages."""
from pathlib import Path
from shutil import copyfile, copytree, rmtree

base = Path(__file__).resolve().parent
dst = base / "target/deployment"
src = base.parent
if dst.exists():
    rmtree(dst)
for source, target in [
    (base / "data", "data"),
    (base / "proof", "proof"),
    (base / "packages/assertion/data", "application"),
    (src / "m01/packages/substitution/data", "rules"),
    (src / "l1/packages/set/finite/data", "sets"),
    (src / "mse12/packages/primitives/data", "primitives"),
    (src / "mse12/packages/structure/data", "structure"),
]:
    copytree(source, dst / target)
copyfile(base / "mounts.schemeta", dst / "mounts.schemeta")

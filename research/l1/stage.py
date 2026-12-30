"""Build a temporary WD1 deployment. The application owns all three examples."""
from pathlib import Path
from shutil import copytree, copyfile, rmtree
base = Path(__file__).resolve().parent
dst = base / 'target' / 'deployment'
if dst.exists():
    rmtree(dst)
copytree(base/'data', dst/'data')
copyfile(base/'mounts.schemeta', dst/'mounts.schemeta')
copytree(base/'packages', dst/'packages')
copytree(base.parent/'mse12/packages/math/positive/data', dst/'packages/math/positive/data')

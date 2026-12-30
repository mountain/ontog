"""Mount the frozen packages beside W1. Never edit either source directory."""
import shutil
from pathlib import Path

base = Path(__file__).resolve().parent
mse = base.parent / 'mse12'
root = base / 'target' / 'scene'
if root.exists():
    shutil.rmtree(root)
root.mkdir(parents=True)
shutil.copytree(mse/'packages', root/'packages')
shutil.copyfile(mse/'mounts.schemeta', root/'mounts.schemeta')
for src, name in [('data', 'queries'), ('lesson', 'questions')]:
    shutil.copytree(base/src, root/'examples'/name/'data')

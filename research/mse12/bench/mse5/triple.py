"""Compile a single alternating benchmark using separate adapter source trees."""
import json
import os
from pathlib import Path
import subprocess
import shutil
import sys
import tempfile

HERE = Path(__file__).resolve().parent
MSE = HERE.parents[1]
env = {k: v for k, v in os.environ.items() if k not in ("ONTOG_PREFIX", "ONTOG_ROOT")}
roots = [Path(v).resolve() / "research/mse12" for v in sys.argv[1:3]] + [MSE]
target = MSE / "target"
target.mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(dir=target) as tmp:
    proj = Path(tmp)
    (proj / "src").mkdir()
    manifest = (MSE / "Cargo.toml").read_text().replace('"../../', '"../../../../')
    manifest += '\n[lib]\npath = "../../src/lib.rs"\n'
    manifest += '\n[[bin]]\nname = "mse5-three"\npath = "src/main.rs"\n'
    (proj / "Cargo.toml").write_text(manifest)
    shutil.copyfile(MSE/"Cargo.lock", proj/"Cargo.lock")
    src = (HERE/"triple.rs").read_text()
    for name, root in zip(("full", "rust", "relations"),roots):
        for path in ("Cargo.lock", "Cargo.toml", "src/lib.rs", "src/machine.rs"):
            if (root/path).read_bytes() != (MSE/path).read_bytes():
                raise ValueError(f"different interpreter in {root}")
        (proj/"src"/name).symlink_to(root/"src/bin/mse5",target_is_directory=True)
        src += f"\nadapter!({name},{json.dumps(str(root),ensure_ascii=False)});\n"
    (proj/"src/main.rs").write_text(src)
    subprocess.run(["cargo","build","--release","--locked","--bin","mse5-three"],
                   check=True,cwd=proj,env=dict(env,CARGO_TARGET_DIR=str(target)))
if len(sys.argv) == 3:
    subprocess.run([target/"release/mse5-three","100"],check=True,cwd=MSE,env=env)

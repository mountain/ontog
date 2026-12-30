"""Small size audit. Pass an unmodified Trial 10 root and this project root."""
import json
from pathlib import Path
import re
import sys


def size(root):
    base = Path(root) / "research/mse12"
    result = {}
    for path in sorted((base / "src/bin/mse5").glob("*.rs")):
        source = path.read_text(encoding="utf-8").split("\n#[cfg(test)]")[0]
        # Trial 11 has two test-only methods in the plan implementation.
        source = re.sub(r"    #\[cfg\(test\)\]\n    fn .*?\n    }\n", "", source, flags=re.S)
        if "#[cfg(test)]" in source:
            raise ValueError(f"unaccounted test-only code in {path}")
        result[path.name] = sum(1 for line in source.splitlines()
                                if line.strip() and not line.lstrip().startswith("//"))
    return dict(files=result, total=sum(result.values()),
                binary_bytes=(base / "target/release/mse5").stat().st_size)


if __name__ == "__main__":
    print(json.dumps(dict(trial10=size(sys.argv[1]), trial11=size(sys.argv[2])), indent=2))

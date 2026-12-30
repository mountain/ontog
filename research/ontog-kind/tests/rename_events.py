"""Rebuild the host with renamed relation values and byte-identical Rust sources."""
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
EVENTS = 'piece boundary tail eof ready more done'.split()
PHASES = 'idle waiting partial record ended publishing replying'.split()
NAMES = {v: 'renamed-' + v for v in EVENTS + PHASES}


def rename(file):
    lines = file.read_text().splitlines(keepends=True)
    file.write_text(''.join(line.replace(line.strip(), NAMES[line.strip()])
                            if line.strip() in NAMES else line for line in lines))


def run(binary, examples, mode, program, payload):
    return subprocess.run([binary, mode, examples, program + '.ontog'], input=payload,
                          capture_output=True, timeout=10)


def main():
    original = ROOT / 'target/release/ontog-kind'
    with tempfile.TemporaryDirectory(dir=ROOT.parent) as directory:
        alternate = Path(directory)
        for name in ['src','examples','profile']:
            shutil.copytree(ROOT / name, alternate / name)
        for name in ['Cargo.toml','Cargo.lock']:
            shutil.copyfile(ROOT / name, alternate / name)
        for file in list((alternate / 'profile').glob('*.ontog')) + list((alternate / 'examples').glob('*.ontog')):
            rename(file)
        subprocess.run(['cargo','build','--release','--locked','--manifest-path',alternate / 'Cargo.toml',
                        '--target-dir',alternate / 'target'], cwd=ROOT, check=True)
        other = alternate / 'target/release/ontog-kind'
        for program, payload in [
            ('echo', b'\xff\0abc'), ('first', b'a\r\nb\n'), ('zero', b'a\0\0b'),
            ('broadcast', b'hangzhou\r\nnanjing'), ('multimodal', b''), ('double', b'')
        ]:
            mode = 'check' if program == 'double' else 'flow'
            old = run(original, ROOT / 'examples', mode, program, payload)
            new = run(other, alternate / 'examples', mode, program, payload)
            assert old.returncode == new.returncode == int(program == 'double'), (program, old.stderr, new.stderr)
            assert old.stdout == new.stdout
            if program == 'double':
                assert b'cycle without input progress' in new.stderr and b'renamed-publishing' in new.stderr
            else:
                assert old.stdout
            print(program, new.returncode, len(new.stdout))


if __name__ == '__main__':
    main()

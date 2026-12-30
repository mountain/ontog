"""Read a suspended machine as facts, then perturb it to distinguish resume from replay."""
import json
from pathlib import Path
from shutil import copyfile, copytree
import subprocess
import sys
from tempfile import TemporaryDirectory


def run(cli, tmp):
    def invoke(*args, cwd=None, reject=None):
        p = subprocess.run([cli, *map(str, args)], cwd=cwd, capture_output=True, timeout=30)
        if reject:
            assert p.returncode == 1 and not p.stdout and reject in p.stderr.decode(), (args, p)
        else:
            assert p.returncode == 0, (args, p.stderr)
        return p.stdout, p.stderr

    # Both snapshots are outside the mounted directories. Regenerate from source.
    for name, step, q, arg in [('divisors', 413, 'divisors', 'n=360'),
                               ('nearest', 277, 'nearest-prime', 'limit=100')]:
        target = tmp / name
        invoke('pause', target, step, q, arg)
        example = Path('examples/snapshots') / name
        files = lambda d: {p.name: p.read_bytes() for p in d.iterdir()}
        assert files(target) == files(example) and len(files(target)) == 8
        assert invoke('resume', example) == invoke('run', q, arg)
    source = tmp / 'divisors'
    assert (source/'results.list').read_text().count('\n\n') == 18
    # Reuse the register table unmodified as a user-defined relation.
    home = tmp / 'reader'
    for d in ('packages', 'examples/questions', 'examples/queries'):
        copytree(d, home / d)
    copyfile('mounts.schemeta', home / 'mounts.schemeta')
    query = home / 'examples/queries/data'
    copyfile(source / 'registers.map', query / 'observed.relation')
    with (query / 'outputs.schemeta').open('a') as f:
        f.write('\nobserved\n{task:owner}\n{role:role}｜{value:value}\n')
    data, _ = invoke('run', 'observed', 'owner=1', cwd=home)
    assert data.decode() == '{role:role}｜{value:value}\n\nlast\n360\n\nstride\n1\n\ncurrent\n45\n'
    # The same rows support a point lookup via the two roles of the live map.
    copyfile(source / 'registers.map', query / 'observed-keyed.map')
    with (query / 'keys.schemeta').open('a') as f:
        f.write('\nobserved-keyed\nowner\n\nobserved-keyed\nrole\n')
    with (query / 'outputs.schemeta').open('a') as f:
        f.write('\nobserved-keyed\n{task:owner}｜{role:role}\n{value:value}\n')
    current, _ = invoke('run', 'observed-keyed', 'owner=1', 'role=current', cwd=home)
    assert current == b'{value:value}\n\n45\n'
    missing, _ = invoke('run', 'observed-keyed', 'owner=0', 'role=current', cwd=home)
    assert missing == b'{value:value}\n'
    invoke('resume', source, cwd=home, reject='different deployment')

    def replace(directory, table, old, new):
        path = directory / table
        text = path.read_text()
        assert text.count(old) == 1
        path.write_text(text.replace(old, new))

    # An intentional change to just one live register. No query, inputs or rules change.
    count = tmp / 'count'
    invoke('pause', count, 413, 'divisor-count', 'n=360')
    original, stats = invoke('resume', count)
    assert original == b'{integer:total}\n\n24\n'
    replace(count, 'registers.map', '\n0\ncurrent\n16\n', '\n0\ncurrent\n26\n')
    changed, stats2 = invoke('resume', count)
    assert changed == b'{integer:total}\n\n34\n' and stats == stats2
    # Alter only the interval end. No more candidate should be fetched.
    stopped = copytree(source, tmp / 'early')
    replace(stopped, 'registers.map', '\nlast\n360\n', '\nlast\n45\n')
    data, stats3 = invoke('resume', stopped)
    assert data == (source/'results.list').read_bytes()
    assert json.loads(stats3)['laws']['math/positive/divides.law'] == 45

    # Probe the role binding exactly when the 45th divisibility test is pending.
    pending = tmp / 'law'
    invoke('pause', pending, 409, 'divisors', 'n=360')
    replace(pending, 'bindings.map', '\n3\nn\n360\n', '\n3\nn\n361\n')
    answer, _ = invoke('run', 'divisors', 'n=360')
    assert invoke('resume', pending)[0] == answer.replace(b'\n\n45\n', b'\n')
    # End just the suspended interval. The other frames still have to return.
    done = copytree(source, tmp / 'pc')
    replace(done, 'tasks.stack', '\nboundary\n', '\ndone\n')
    assert invoke('resume', done)[0] == data
    # A saved prefix is reused literally, including equal occurrences.
    changed_prefix = copytree(source, tmp / 'occurrence')
    replace(changed_prefix, 'results.list', '\n\n45\n', '\n\n40\n')
    assert invoke('resume', changed_prefix)[0] == answer.replace(b'\n\n45\n', b'\n\n40\n')

    for i, (name, old, new, why) in enumerate([
        ('tasks.stack', '\n3\n3\nmath/', '\n3\n9\nmath/', 'broken task key'),
        ('returns.map', '\n3\n2\nstart\ndone\n', '\n3\n2\nstart\nmissing\n', 'return disagrees'),
        ('returns.map', '\n3\n2\nstart\ndone\n', '\n3\n0\nstart\ndone\n', 'broken return'),
        ('bindings.map', '\n3\nn\n360\n', '\n3\nd\n45\n', 'duplicate state key'),
        ('control.relation', '\n5000000\n', '\n397\n', 'invalid work budget'),
        ('control.relation', '\n5000000\n', '\n398\n', 'budget exhausted'),
        ('control.relation', '\nfalse\n', '\ntrue\n', 'incomplete checkpoint'),
        ('tasks.stack', '\nboundary\n', '\nunknown\n', 'unknown state'),
    ]):
        dest = copytree(source, tmp / f'reject-{i}')
        replace(dest, name, old, new)
        invoke('resume', dest, reject=why)
    print('Task PC, binding, saved prefix and reuse as facts and a keyed map verified. Register 16 to 26 changed 24 to 34, '
          'end 360 to 45 stopped at the prefix. Nine invalid restarts rejected.')


if __name__ == '__main__':
    if not __debug__ or len(sys.argv) > 2:
        sys.exit('usage: python3 -B checks/live.py [BINARY]')
    with TemporaryDirectory() as d:
        run(Path(sys.argv[1] if len(sys.argv) == 2 else 'target/release/ontog-finite').resolve(), Path(d))

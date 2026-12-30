"""Time the existing internal Library::plan in both revisions, without running a flow.

Compile a temporary crate root from each unmodified lib.rs and a tiny main.
Only the three module paths are made absolute. Both harnesses use the exact
same release dependencies (run sh check.sh first). No production edits.
"""
from pathlib import Path
from statistics import median
import json
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
MAIN = r"""
fn main() {
    use std::{hint::black_box, time::Instant};
    let name=std::env::args().nth(1).unwrap();
    let ok=name!="double.ontog";
    let mut lib=Library::new("examples");
    let start=Instant::now();
    let result=lib.plan(&name);
    let first=start.elapsed().as_nanos();
    assert_eq!(result.is_ok(),ok);
    let mut fresh=Vec::new();
    for _ in 0..15 {
        let mut l=Library::new("examples");
        let start=Instant::now();
        let v=l.plan(black_box(&name));
        fresh.push(start.elapsed().as_nanos());
        assert_eq!(v.is_ok(),ok);
    }
    fresh.sort_unstable();
    let hit=if ok {
        let start=Instant::now();
        for _ in 0..20000 {
            drop(black_box(lib.plan(black_box(&name)).unwrap()));
        }
        start.elapsed().as_nanos() as f64/20000.
    } else {0.};
    println!("{} {} {:.2}", first, fresh[7], hit);
}
"""


def compile_probe(src, exe):
    code = (src / 'lib.rs').read_text()
    for name, file in [('flow', 'flow/mod.rs'), ('module', 'module.rs'), ('source', 'source.rs')]:
        line = ('pub ' if name != 'module' else '') + 'mod ' + name + ';'
        assert code.count(line) == 1
        code = code.replace(line, '#[path=' + json.dumps(str(src / file),ensure_ascii=False) + ']\n' + line)
    deps = ROOT / 'target/release/deps'
    args = ['rustc', '-O', '--edition=2021', '--crate-name=probe', '-L', f'dependency={deps}']
    for name in ('ontog', 'ontog_wd1'):
        libs = list(deps.glob(f'lib{name}-*.rlib'))
        if len(libs)!=1:
            raise SystemExit(f"Expected one release build of {name}, found {libs}")
        args.extend(['--extern',f'{name}={libs[0]}'])
    subprocess.run([*args, '-o', exe, '-'], input=(code + MAIN).encode(), check=True)


def main(before):
    with tempfile.TemporaryDirectory() as folder:
        probes = [Path(folder) / v for v in ('baseline', 'contracts')]
        for src, exe in zip((before, ROOT), probes):
            compile_probe(src / 'src', exe)
        print('program','driver','cold_us','fresh_us','hit_ns','cold_samples_ns','fresh_samples_ns','hit_samples_ns',sep='\t')
        for stem in ('echo','broadcast','lines','diagram','multimodal','double'):
            data = [[], []]
            for i in range(11):
                for j in ((0,1) if i%2 else (1,0)):
                    out=subprocess.check_output([probes[j],stem+'.ontog'],cwd=ROOT)
                    data[j].append(tuple(map(float,out.split())))
            for exe, samples in zip(probes,data):
                cold, fresh, hit=zip(*samples)
                print(stem,exe.name,median(cold)/1000,median(fresh)/1000,
                      median(hit) if stem!='double' else 'NA',
                      ','.join(str(int(n)) for n in cold),','.join(str(int(n)) for n in fresh),
                      ','.join(map(str,hit)) if stem!='double' else 'NA',sep='\t',flush=True)


if __name__=='__main__':
    if len(sys.argv)!=2:
        raise SystemExit('usage: python3 tests/preflight_bench.py BASELINE_CRATE')
    main(Path(sys.argv[1]).resolve(strict=True))

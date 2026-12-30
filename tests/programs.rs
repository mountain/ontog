//! Compile the published sources, then exercise the regular engine with strings.
use ontog::{feedback::DONE, Engine, Program};
use std::{
    fs,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn compile(name: &str, relations: usize, transitions: usize) -> Engine {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let temp = std::env::temp_dir().join(format!("ontog-{name}-{}-{nonce}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let dir = temp.join("tables");
    let output = Command::new(env!("CARGO_BIN_EXE_compile_rules"))
        .arg(root.join("programs").join(name))
        .arg(&dir)
        .output()
        .unwrap();
    let engine = Engine::from_dir(&dir);
    fs::remove_dir_all(temp).unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let summary: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(summary["verified_via_reverse"], transitions);
    let engine = engine.unwrap();
    let program = engine.program().unwrap();
    assert_eq!(
        (program.relations(), program.transitions()),
        (relations, transitions)
    );
    engine
}

fn check(p: &Program, relation: &str, input: &str, expected: &str) -> usize {
    let done = p.run(relation, input, 1_000_000).unwrap();
    assert_eq!(done.relation, DONE, "{relation} {input}");
    assert_eq!(done.queue, expected, "{relation} {input}");
    done.steps
}

#[test]
fn signed_arithmetic_and_resumption() {
    let engine = compile("arithmetic", 264, 2806);
    let p = engine.program().unwrap();
    for a in -20_i64..=20 {
        check(p, "求后继", &format!("{a}#"), &(a + 1).to_string());
        for b in -20..=20 {
            let input = format!("{a},{b}#");
            for (operation, answer) in [("求和", a + b), ("求差", a - b), ("求积", a * b)] {
                check(p, operation, &input, &answer.to_string());
            }
        }
    }
    // Digits far beyond the oracle's fixed-width integers.
    let nines = "9".repeat(80);
    let power = format!("1{}", "0".repeat(80));
    check(p, "求和", &format!("{nines},1#"), &power);
    check(p, "求差", &format!("1,{power}#"), &format!("-{nines}"));
    check(
        p,
        "求积",
        &format!("-12,{power}#"),
        &format!("-12{}", "0".repeat(80)),
    );
    check(p, "求积", &format!("0,-{nines}#"), "0");
    assert_eq!(check(p, "求本位后继", "991#", "002"), 4);
    assert_eq!(check(p, "求和", "123,456#", "579"), 107);
    assert_eq!(check(p, "求积", "123,456#", "56088"), 299);
    let saved = p.run("求积", "123,456#", 117).unwrap();
    assert_ne!(saved.relation, DONE);
    assert_eq!(
        saved.steps + check(p, &saved.relation, &saved.queue, "56088"),
        299
    );
}

// Independent model: one array, a cursor and a direction of travel. Compare
// the whole tape at every simulated head step, including both blank edges.
fn check_tape(p: &Program, number: &str) -> usize {
    let mut tape = number.as_bytes().to_vec();
    let mut head = 0;
    let mut scanning = true;
    let mut halted = false;
    let start = format!("/{number}#");
    let mut queue = start.clone();
    let run = p
        .trace("寻找个位", &start, 100_000, |name, ch, target| {
            if matches!(name, "判断是否读完" | "求本位后继") {
                assert!(!halted);
                assert_eq!(
                    name,
                    if scanning {
                        "判断是否读完"
                    } else {
                        "求本位后继"
                    }
                );
                let (right, left) = queue.strip_suffix('/').unwrap().split_once('#').unwrap();
                assert_eq!(left.len(), head);
                assert!(left
                    .bytes()
                    .rev()
                    .chain(right.bytes())
                    .eq(tape.iter().copied()));
                if scanning && head < tape.len() {
                    head += 1;
                } else if scanning {
                    scanning = false;
                    head -= 1;
                } else if tape[head] == b'9' {
                    tape[head] = b'0';
                    if head == 0 {
                        tape.insert(0, b'_');
                    } else {
                        head -= 1;
                    }
                } else {
                    tape[head] = if tape[head] == b'_' {
                        b'1'
                    } else {
                        tape[head] + 1
                    };
                    halted = true;
                }
            }
            assert_eq!(queue.remove(0), ch);
            queue.push_str(target.split_once('｜').unwrap().1);
            Ok(())
        })
        .unwrap();
    assert!(halted);
    assert_eq!(run.relation, DONE);
    assert_eq!(run.queue, queue);
    let (left, right) = queue.strip_suffix('#').unwrap().split_once('/').unwrap();
    assert_eq!(left.len(), head);
    assert!(left.bytes().rev().chain(right.bytes()).eq(tape));
    run.steps
}

#[test]
fn turing_machine_uses_the_same_engine() {
    let engine = compile("turing", 27, 298);
    let p = engine.program().unwrap();
    for n in 0..=200 {
        check_tape(p, &n.to_string());
    }
    for n in ["999", "1099", "99999", &"9".repeat(64)] {
        check_tape(p, n);
    }
    assert_eq!(check(p, "寻找个位", "/123#", "21/4#"), 27);
    assert_eq!(check(p, "寻找个位", "/199#", "/200#"), 47);
    assert_eq!(check(p, "寻找个位", "/999#", "/1000#"), 58);
    let saved = p.run("寻找个位", "/199#", 6).unwrap();
    assert_eq!(saved.relation, "判断是否读完");
    assert_eq!(saved.queue, "99#1/");
    assert_eq!(check(p, &saved.relation, &saved.queue, "/200#"), 41);
}

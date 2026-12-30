//! Exercise the CLI from outside the package and verify the exported figures
//! separately from the number and point constructors.
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Lesson(PathBuf);
impl Lesson {
    fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "ontog-lesson-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Lesson(path)
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ontog-geo"))
            .current_dir(&self.0)
            .args(["--out", "book"])
            .args(args)
            .output()
            .unwrap()
    }
    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.0.join("book").join(file)).unwrap()
    }
    fn make(&self, args: &[&str]) -> Value {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_str(&self.read("bank.json")).unwrap()
    }
}
impl Drop for Lesson {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn label<'a>(svg: &'a str, segment: &str) -> &'a str {
    svg.split_once(&format!("data-segment=\"{segment}\""))
        .unwrap()
        .1
        .split_once('>')
        .unwrap()
        .1
        .split_once('<')
        .unwrap()
        .0
}
fn length(svg: &str, segment: &str) -> f64 {
    let point = |name: char| -> [f64; 2] {
        let node = svg
            .split_once(&format!("data-point=\"{name}\""))
            .unwrap()
            .1
            .split_once("/>")
            .unwrap()
            .0;
        ["cx", "cy"].map(|key| {
            node.split_once(&format!("{key}=\""))
                .unwrap()
                .1
                .split_once('"')
                .unwrap()
                .0
                .parse()
                .unwrap()
        })
    };
    let mut names = segment.chars();
    let [x, y] = point(names.next().unwrap());
    let [u, v] = point(names.next().unwrap());
    (x - u).hypot(y - v)
}

#[test]
fn all_32_exercises_match_their_diagrams_and_keep_the_solution_separate() {
    let lesson = Lesson::new();
    let bank = lesson.make(&["bank"]);
    let items = bank.as_array().unwrap();
    assert_eq!(items.len(), 32);
    let student = lesson.read("student/questions.jsonl");
    let solutions = lesson.read("answer/solutions.jsonl");
    assert_eq!(student.lines().count(), items.len());
    assert_eq!(solutions.lines().count(), items.len());
    assert!(!lesson.read("index.html").contains("/*__DATA__*/"));
    for ((item, q), s) in items.iter().zip(student.lines()).zip(solutions.lines()) {
        let q: Value = serde_json::from_str(q).unwrap();
        let s: Value = serde_json::from_str(s).unwrap();
        assert_eq!(q["id"], item["id"]);
        assert_eq!(q["question"], item["question"]);
        assert_eq!(s["id"], item["id"]);
        assert_eq!(s["steps"], item["steps"]);
        assert_eq!(s["cm"], item["x"]);
        assert_eq!(q.as_object().unwrap().len(), 4);
        for key in ["x", "cm", "steps", "bindings", "source"] {
            assert!(q.get(key).is_none());
        }
        let values = item["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_i64().unwrap())
            .collect::<Vec<_>>();
        let (a, b, x) = (values[0], values[1], item["x"].as_i64().unwrap());
        assert!(x > 0);
        let givens: &[&str] = match item["kind"].as_str().unwrap() {
            "altitude" => {
                assert_eq!(a * b, x * x);
                &["AD", "DB"]
            }
            "tangent" => {
                assert_eq!(a * b, x * x);
                &["PA", "PB"]
            }
            "chords" => {
                assert_eq!(a * b, x * values[2]);
                &["PA", "PB", "PC"]
            }
            "rectangle" => {
                assert_eq!(a * a + b * b, x * x);
                &["AB", "BC"]
            }
            other => panic!("unknown family {other}"),
        };
        let target = item["target"].as_str().unwrap();
        for lang in 0..2 {
            assert!(q["question"][lang].as_str().unwrap().contains(target));
            assert!(s["steps"][2][lang]
                .as_str()
                .unwrap()
                .contains(&format!("{x} cm")));
        }
        for path in q["images"].as_array().unwrap() {
            let file = path.as_str().unwrap();
            for stage in ["student", "step1", "step2", "answer"] {
                let svg = lesson.read(&format!("{stage}/{file}"));
                assert!(svg.starts_with("<svg ") && svg.trim_end().ends_with("</svg>"));
                assert!(!svg.contains('{') && !svg.contains("NaN"));
                if stage == "answer" {
                    assert_eq!(label(&svg, target), x.to_string())
                } else {
                    assert_eq!(label(&svg, target), "?")
                }
                let scale = length(&svg, target) / x as f64;
                for (&seg, &n) in givens.iter().zip(&values) {
                    assert_eq!(label(&svg, seg), n.to_string());
                    assert!((length(&svg, seg) - n as f64 * scale).abs() < 0.0001);
                }
            }
        }
    }
}

#[test]
fn exact_reading_rejects_mismatched_languages_and_unsatisfiable_inputs() {
    let lesson = Lesson::new();
    for args in [
        &["one", "rectangle", "4", "2"][..], // no integral diagonal
        &["one", "altitude", "0", "9"],
        &["one", "chords", "4", "9", "5"],
        &["one", "tangent", "4"],
    ] {
        assert!(!lesson.run(args).status.success());
    }
    assert!(!lesson.0.join("book").exists());
    let first = lesson.make(&["one", "rectangle", "84", "35"]);
    assert_eq!(first[0]["x"], 91);
    let zh = first[0]["question"][0].as_str().unwrap();
    let en = first[0]["question"][1].as_str().unwrap();
    assert_eq!(lesson.make(&["zh", zh]), first);
    assert_eq!(lesson.make(&["en", en]), first);
    assert_eq!(lesson.make(&["both", zh, en]), first);
    assert!(!lesson
        .run(&["both", zh, &en.replace("84", "12")])
        .status
        .success());
    assert_eq!(
        lesson.make(&["sample", "42"]),
        lesson.make(&["sample", "42"])
    );
}

#[test]
fn a_new_family_is_loaded_from_files_and_premature_answers_are_rejected() {
    let lesson = Lesson::new();
    let dir = lesson.0.join("custom").join("diagonal");
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/rectangle");
    for sub in ["", "figure"] {
        fs::create_dir_all(dir.join(sub)).unwrap();
        for entry in fs::read_dir(source.join(sub)).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file() {
                fs::copy(entry.path(), dir.join(sub).join(entry.file_name())).unwrap();
            }
        }
    }
    let args = ["--templates", "custom", "one", "diagonal", "12", "5"];
    let bank = lesson.make(&args);
    assert_eq!(bank[0]["x"], 13);
    assert_eq!(bank[0]["kind"], "diagonal");
    let figure = dir.join("figure/30-0.txt");
    let xml = fs::read_to_string(&figure).unwrap();
    fs::write(&figure, xml.replace("{answer:x}", "{n:x}")).unwrap();
    let err = lesson.run(&args);
    assert!(!err.status.success());
    assert!(String::from_utf8_lossy(&err.stderr).contains("answer visibility"));
}

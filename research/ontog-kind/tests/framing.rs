//! Run with `cargo test --test framing -- --ignored --nocapture` in a full checkout.
//! Checks the WD1 source bodies, not a normalized relation or rendered output.
use ontog_kind::source::parse;
use std::{fs, path::Path, process::Command};

fn tracked(root: &Path, dirs: &[&str]) -> Vec<String> {
    let result = Command::new("git")
        .current_dir(root)
        .args(["ls-files", "-z", "--"])
        .args(dirs)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let kinds = "relation schemeta collect law stack vocabulary article map interval exists predicate maximum scan list once count progression first null set minimum length last head domain";
    String::from_utf8(result.stdout)
        .unwrap()
        .split_terminator('\0')
        .filter(|path| {
            path.rsplit_once('.')
                .is_some_and(|(_, ext)| kinds.split_whitespace().any(|kind| ext == kind))
        })
        .map(String::from)
        .collect()
}

fn wrap(name: &str, text: &str, indent: &str) -> String {
    let mut block = format!("{name} {{\n");
    for line in text.lines() {
        block.push_str(indent);
        // An unindented closing brace would end the definition. The deeper
        // brace is data. In either layout preserve an existing escape run.
        let rest = line.trim_start_matches([' ', '\t']);
        let tail = rest.trim_end_matches([' ', '\t']);
        if tail.trim_start_matches('\\') == "}"
            && (tail.starts_with('\\') || (indent.is_empty() && rest == line))
        {
            block.push_str(&line[..line.len() - rest.len()]);
            block.push('\\');
            block.push_str(rest);
        } else {
            block.push_str(line);
        }
        block.push('\n');
    }
    block.push('}');
    block
}

#[test]
#[ignore = "requires the complete research corpus in a Git checkout"]
fn historical_wd1_sources() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = here.join("../..");
    let spec = here.join("../../../ontog-spec");
    if !repo.join(".git").exists() || !repo.join("research/m07/data/source.relation").is_file() {
        eprintln!("No full research checkout. Skipping framing audit.");
        return;
    }
    let mut inputs = vec![(
        &repo,
        tracked(
            &repo,
            &[
                "research/w1",
                "research/l1",
                "research/m0*",
                "research/mse12",
            ],
        ),
    )];
    if spec.join(".git").exists() {
        inputs.push((&spec, tracked(&spec, &["profile", "conformance/corpus"])));
    }
    let mut files = 0;
    let mut reports = 0;
    for (root, paths) in inputs {
        assert!(!paths.is_empty(), "empty corpus at {}", root.display());
        eprintln!("{} sources from {}", paths.len(), root.display());
        for path in paths {
            let text = fs::read_to_string(root.join(&path)).unwrap();
            let name = path.rsplit('/').next().unwrap();
            // The 12 historical MSE exports are named C1..P3, not N1 atoms.
            let report = path.starts_with("research/mse12/reports/mse/relations/")
                && name.strip_suffix(".relation").is_some_and(|id| {
                    matches!(id.as_bytes(), [b'C' | b'D' | b'L' | b'P', b'1'..=b'3'])
                });
            files += 1;
            reports += usize::from(report);
            for indent in ["", "    "] {
                for key in ["sample.relation", name] {
                    let result = parse(&wrap(key, &text, indent));
                    if report && key == name {
                        assert!(
                            result
                                .unwrap_err()
                                .to_string()
                                .contains("invalid definition"),
                            "{path}"
                        );
                        continue;
                    }
                    let parsed =
                        result.unwrap_or_else(|e| panic!("{path} as {key} with {indent:?}: {e}"));
                    assert!(
                        parsed.imports.is_empty() && parsed.definitions.len() == 1,
                        "{path}"
                    );
                    assert!(
                        parsed.definitions[key] == text,
                        "body changed in {path} as {key} with {indent:?}"
                    );
                }
            }
        }
    }
    assert_eq!(reports, 12);
    eprintln!("Both layouts: {files}/{files} bodies exact under a neutral name, {}/{} exact under original names, {reports} uppercase exports rejected per WD1 N1.",files-reports,files);
}

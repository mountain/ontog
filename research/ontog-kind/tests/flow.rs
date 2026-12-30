use ontog::PyRandom;
use ontog_kind::{flow::Stats, Args, Library, Value};
use ontog_wd1::Table;
use std::{
    fs,
    io::{self, Cursor, Write},
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
};

fn text(v: &Value) -> &str {
    std::str::from_utf8(&v.bytes).unwrap()
}

struct Lab(PathBuf);
impl Lab {
    fn new() -> Self {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "flow-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        for item in fs::read_dir("examples").unwrap() {
            let f = item.unwrap();
            if f.path().extension().is_some_and(|e| e == "ontog") {
                fs::copy(f.path(), root.join(f.file_name())).unwrap();
            }
        }
        Self(root)
    }
    fn graph(&self, mode: &str, links: &str) -> Library {
        let meta=format!("flow.schemeta {{\n{{relation:entry}}｜{{reading:mode}}\n\npipes.relation\n{mode}\n}}\n");
        let table = format!("pipes.relation {{\n{{port:from}}｜{{port:to}}\n\n{links}\n}}");
        fs::write(self.0.join("check.ontog"), format!("{meta}{table}")).unwrap();
        Library::new(&self.0)
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}

#[test]
fn only_reachable_programs_run_and_their_choices_are_shared() -> io::Result<()> {
    let mut lib = Library::new("examples");
    let page = lib.page("page.ontog", "squared.relation")?;
    for (leg, h, area) in [("3", 5, 25), ("6", 10, 100), ("5", 13, 169), ("8", 17, 289)] {
        let mut s = lib.session(91);
        let args = Args::from([("leg".into(), leg.into())]);
        let q = s.project(&page, "question", &args)?;
        assert!(text(&q).contains(&format!("AC = {leg}")));
        let svg = s.project(&page, "figure", &args)?;
        assert_eq!(svg.media, "image/svg+xml");
        assert_eq!(s.trace.calls, 1);
        assert_eq!(s.trace.rendered, ["zh", "svg"]);
        assert!(s.trace.solved.is_empty());
        let before = s.rng().clone();
        let number = s.project(&page, "area", &args)?;
        assert_eq!(text(&number), area.to_string());
        assert!(text(&s.project(&page, "zh", &args)?).contains(&format!("边长为 {h} ")));
        assert!(text(&s.project(&page, "en", &args)?).contains(&format!("has area {area}.")));
        assert!(Rc::ptr_eq(
            &number.bytes,
            &s.project(&page, "area", &args)?.bytes
        ));
        assert_eq!(s.trace.calls, 2);
        assert_eq!(s.trace.draws, [(0, 1)]);
        assert_eq!(s.trace.solved, ["pythagoras.law", "area.law"]);
        assert_eq!(s.rng().state(), before.state());
        let mut reversed = lib.session(91);
        assert_eq!(reversed.project(&page, "area", &args)?, number);
        assert_eq!(reversed.project(&page, "figure", &args)?, svg);
        assert_eq!(reversed.project(&page, "question", &args)?, q);
        assert_eq!(reversed.rng().state(), before.state());
    }
    Ok(())
}
#[test]
fn echo_and_two_pure_relays_preserve_opaque_bytes() -> io::Result<()> {
    let mut lib = Library::new("examples");
    let data = (0..=255u8).cycle().take(65539).collect::<Vec<_>>();
    for name in ["echo.ontog", "relay.ontog"] {
        let mut out = vec![];
        let st = lib.run_io(name, 42, &mut data.as_slice(), &mut out)?;
        assert_eq!(out, data);
        assert!(st.reads > 1);
        assert_eq!(st.writes, st.reads);
        assert_eq!(st.draws, 0);
        assert_eq!(
            lib.run_io(name, 42, &mut io::empty(), &mut out)?,
            Stats::default()
        );
        assert_eq!(out, data);
    }
    Ok(())
}
#[test]
fn one_read_two_identical_puts_and_no_interpretation_of_payload() -> io::Result<()> {
    let d = Lab::new();
    let mut lib=d.graph("lines","{_get:stdin}\n{notice:body}\n\n{notice:zh}\n{_put:stdout}\n\n{notice:zh}\n{_put:stdout}\n\n{_get:stdin}\n{_put:stdout}");
    let mut out = vec![];
    let mut input = "a\r\n\n{(echo.ontog)}\n零\0一".as_bytes();
    let st = lib.run_io("check.ontog", 1, &mut input, &mut out)?;
    assert_eq!(st.reads, 4);
    assert_eq!(st.writes, 12);
    assert_eq!(st.calls, 4);
    assert_eq!(st.hits, 4);
    let expected = ["a", "", "{(echo.ontog)}", "零\0一"]
        .map(|x| format!("【简报】{x}\n【简报】{x}\n{x}\n"))
        .concat();
    assert_eq!(out, expected.as_bytes());
    Ok(())
}

#[test]
fn data_cannot_acquire_capabilities_or_induce_a_retry() -> io::Result<()> {
    let d = Lab::new();
    let cases=[
        ("chunks","[_get:file]\n[_put:stdout]"),
        ("chunks","[_get:stdin]\n[_put:file]"),
        ("lines","{_get:stdin}\n{notice:body}\n\n{_get:stdin}\n{notice:body}\n\n{notice:zh}\n{_put:stdout}"),
        ("lines","{_get:stdin}\n{_put:stdout}\n\n{notice:zh}\n{notice:body}"),
        ("lines","{_get:stdin}\n{_put:stdout}\n\n{area:area}\n{_put:stdout}"),
        ("lines","{_get:stdin}\n{_put:stdout}\n\n{echo:zh}\n{_put:stdout}"),
        ("lines","{_get:stdin}\n{check:body}\n\n{check:zh}\n{_put:stdout}"),
        ("lines","{_get:stdin}\n{geometry:leg}\n\n{geometry:svg}\n{_put:stdout}"),
        ("lines","{weather:zh}\n{_put:stdout}"),
        ("chunks","[_get:stdin]\n{_put:stdout}"),
        ("program","{_get:stdin}\n{output:zh}"),
    ];
    for (mode, links) in cases {
        let mut lib = d.graph(mode, links);
        let mut src = Cursor::new(b"5\n");
        let mut out = vec![];
        assert!(
            lib.run_io("check.ontog", 1, &mut src, &mut out).is_err(),
            "{links}"
        );
        assert_eq!(src.position(), 0);
        assert!(out.is_empty());
    }
    let mut library = Library::new("examples");
    let effect = Table::parse("x.relation", "{bytes:svg}\n\n[(diagram.ontog):q]")?;
    let mut s = library.session(9);
    assert!(s
        .project(&effect, "svg", &Args::new())
        .unwrap_err()
        .to_string()
        .contains("run_io"));
    assert!(s.trace.draws.is_empty());
    Ok(())
}

#[test]
fn bad_second_projection_does_not_publish_a_partial_record() {
    let d = Lab::new();
    let mut lib=d.graph("lines","{_get:stdin}\n{_put:stdout}\n\n{_get:stdin}\n{squared:leg}\n\n{squared:area}\n{_put:stdout}");
    let mut input = &b"5\nno-match\n3\n"[..];
    let mut out = vec![];
    assert!(lib.run_io("check.ontog", 1, &mut input, &mut out).is_err());
    assert_eq!(out, b"5\n169\n");
    assert_eq!(input, b"3\n");
}

#[test]
fn short_writes_are_completed_but_fatal_errors_are_not_retried() {
    #[derive(Default)]
    struct Fault {
        writes: u32,
        data: Vec<u8>,
    }
    impl Write for Fault {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.writes += 1;
            if self.writes == 1 {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if self.data.len() >= 2 {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            self.data.push(buf[0]);
            Ok(1)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut dst = Fault::default();
    let mut input = &b"5\n3\n"[..];
    let err = Library::new("examples")
        .run_io("lines.ontog", 42, &mut input, &mut dst)
        .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
    assert_eq!(dst.data, b"16");
    assert_eq!(dst.writes, 4);
    assert_eq!(input, b"3\n");
}

#[test]
fn sustained_stream_matches_one_advancing_rng_including_singletons() -> io::Result<()> {
    let mut lib = Library::new("examples");
    let mut expected = PyRandom::new(28);
    let mut rows = String::new();
    let mut wanted = String::new();
    for i in 0..10000 {
        let city = if i % 3 == 0 { "nanjing" } else { "hangzhou" };
        rows += city;
        rows += "\n";
        assert_eq!(expected.below(1), 0);
        let k = expected.below(if city == "nanjing" { 1 } else { 3 });
        let title = if city == "nanjing" {
            "南京今日多云，最高气温21℃"
        } else if k == 2 {
            "杭州今日晴，最高气温26℃"
        } else {
            "杭州今日阵雨，最高气温23℃"
        };
        wanted += title;
        wanted += "\n";
    }
    let lab = Lab::new();
    let mut many = lab.graph(
        "lines",
        "{_get:stdin}\n{weather:city}\n\n{weather:headline}\n{_put:stdout}",
    );
    let mut out = vec![];
    let st = many.run_io("check.ontog", 28, &mut rows.as_bytes(), &mut out)?;
    assert_eq!(st.reads, 10000);
    assert_eq!(st.writes, 10000);
    assert_eq!(st.draws, 20000);
    assert_eq!(st.solves, 0);
    assert_eq!(out, wanted.as_bytes());
    let mut out = vec![];
    let st = lib.run_io(
        "broadcast.ontog",
        42,
        &mut &b"hangzhou\nnanjing\n"[..],
        &mut out,
    )?;
    assert_eq!(st.draws, 4);
    assert_eq!(st.solves, 2);
    assert_eq!(st.writes, 4);
    assert!(String::from_utf8(out)
        .unwrap()
        .starts_with("【简报】杭州今日阵雨"));
    Ok(())
}

#[test]
fn line_mode_rejects_invalid_or_oversize_records_before_any_output() {
    let mut lib = Library::new("examples");
    for bytes in [vec![0xff], vec![b'5'; (1 << 20) + 1]] {
        let mut dst = vec![];
        assert!(lib
            .run_io("lines.ontog", 42, &mut bytes.as_slice(), &mut dst)
            .is_err());
        assert!(dst.is_empty());
    }
}
#[test]
fn diagram_is_a_single_effect_with_no_stdin_or_solution() -> io::Result<()> {
    let mut lib = Library::new("examples");
    let mut input = &b"untouched"[..];
    let mut svg = vec![];
    let st = lib.run_io("diagram.ontog", 42, &mut input, &mut svg)?;
    assert_eq!((st.reads, st.writes, st.draws, st.solves), (0, 1, 1, 0));
    assert_eq!(input, b"untouched");
    let p = lib.page("page.ontog", "exercise.relation")?;
    let from_template = lib.session(42).project(&p, "svg", &Args::new())?;
    assert_eq!(svg, &*from_template.bytes);
    Ok(())
}

#[path = "flow/transitions.rs"]
mod transitions;

use super::{Lab, Library};
use std::{
    fs,
    io::{self, BufReader},
};

const FIRST: &str = include_str!("../../examples/first.ontog");
const DEFAULTS: &str = include_str!("../../profile/streams.ontog");

impl Lab {
    fn source(&self, code: &str) -> Library {
        fs::write(self.0.join("local.ontog"), code).unwrap();
        Library::new(&self.0)
    }
}

#[test]
fn a_single_target_changes_how_much_input_is_consumed() -> io::Result<()> {
    let lab = Lab::new();
    let mut input = &b"a\r\nb\n"[..];
    let mut dst = vec![];
    let mut trace = vec![];
    let stats = Library::new("examples").run_io_observed(
        "first.ontog",
        1,
        &mut input,
        &mut dst,
        |state, action, event, target| trace.push(format!("{state} {action} {event} {target}")),
    )?;
    assert_eq!(
        trace,
        [
            "collect through-lf boundary terminated",
            "terminated resolve-without-cr ready print",
            "print end-with-lf done stop"
        ]
    );
    assert_eq!(dst, b"a\n");
    assert_eq!(input, b"b\n");
    assert_eq!((stats.reads, stats.writes, stats.draws), (1, 1, 0));
    let looped = FIRST.replace("done\n    stop", "done\n    collect");
    dst.clear();
    let mut input = &b"a\r\nb\n"[..];
    let stats = lab
        .source(&looped)
        .run_io("local.ontog", 1, &mut input, &mut dst)?;
    assert_eq!(dst, b"a\nb\n");
    assert!(input.is_empty());
    assert_eq!((stats.reads, stats.writes, stats.draws), (2, 2, 0));
    Ok(())
}

#[test]
fn a_local_import_even_redefines_an_existing_mode_without_rebuilding() -> io::Result<()> {
    let lab = Lab::new();
    let program = include_str!("../../examples/echo.ontog");
    let profile = DEFAULTS
        .replace("done\n    receive", "done\n    stop")
        .replace("16384", "3");
    fs::write(lab.0.join("local-rules.ontog"), profile)?;
    let mut lib = lab.source(&format!("{{local-rules.ontog}}\n{program}"));
    let mut input = &b"12345678"[..];
    let mut dst = vec![];
    let stats = lib.run_io("local.ontog", 0, &mut input, &mut dst)?;
    assert_eq!(dst, b"123");
    assert_eq!(input, b"45678");
    assert_eq!(stats.reads, 1);
    Ok(())
}

#[test]
fn split_utf8_delimiters_empty_records_and_bare_cr_at_eof() -> io::Result<()> {
    let lab = Lab::new();
    let mut lib = lab.graph("lines", "{_get:stdin}\n{_put:stdout}");
    let bytes = "杭州\r\n\n\r\r\n尾\r".as_bytes();
    for cap in 1..=bytes.len() + 1 {
        let mut dst = vec![];
        let mut input = BufReader::with_capacity(cap, bytes);
        let mut events = Vec::new();
        let stats =
            lib.run_io_observed("check.ontog", 0, &mut input, &mut dst, |_, _, event, _| {
                if event != "piece" {
                    events.push(event.to_string())
                }
            })?;
        assert_eq!(stats.reads, 4);
        assert_eq!(dst, "杭州\n\n\r\n尾\r\n".as_bytes());
        assert_eq!(
            events,
            [
                "boundary", "ready", "done", "boundary", "ready", "done", "boundary", "ready",
                "done", "tail", "ready", "done", "eof"
            ]
        );
    }
    Ok(())
}

#[test]
fn binary_framing_and_suffix_come_from_local_relations() -> io::Result<()> {
    let mut lib = Library::new("examples");
    let mut dst = vec![];
    let mut input = BufReader::with_capacity(1, &b"\xFF\r\0\0\nq"[..]);
    let stats = lib.run_io("zero.ontog", 0, &mut input, &mut dst)?;
    assert_eq!(dst, b"\xff\r||\nq|");
    assert_eq!((stats.reads, stats.writes), (3, 3));
    for (size, terminator, valid) in [
        (4095, true, true),
        (4096, false, true),
        (4096, true, false),
        (4097, false, false),
    ] {
        let mut v = vec![1; size];
        if terminator {
            v.push(0);
        }
        dst.clear();
        let mut input = BufReader::with_capacity(16, v.as_slice());
        assert_eq!(
            lib.run_io("zero.ontog", 0, &mut input, &mut dst).is_ok(),
            valid
        );
        if valid {
            assert_eq!(dst, [&v[..size], b"|"].concat())
        } else {
            assert!(dst.is_empty())
        }
    }
    Ok(())
}

#[test]
fn invalid_transitions_are_refused_before_observing_input() {
    let lab = Lab::new();
    let edge = "    collect\n    through-lf\n    eof\n    stop\n";
    let suffix = "writes.schemeta {\n{action:name}｜{byte:append}\n\nend-with-lf\n255\n}";
    let bad = [
        FIRST.replace(edge, ""),
        FIRST.replace(edge, &format!("{edge}\n{edge}")),
        FIRST.replace("eof\n    stop", "eof\n    collect"),
        FIRST.replace("through-lf", "unknown-action"),
        FIRST.replace("boundary\n    terminated", "boundary\n    absent"),
        FIRST.replace("tail\n    unterminated", "tail\n    stop"),
        FIRST.replace("ready\n    print", "ready\n    stop"),
        FIRST.replace("done\n    stop", "done\n    print"),
        FIRST.replace("resolve-without-cr", "end-with-lf"),
        format!("{FIRST}\n{suffix}\n"),
    ];
    for (i, program) in bad.iter().enumerate() {
        let mut input = &b"123\n"[..];
        let mut dst = vec![];
        let mut lib = lab.source(program);
        assert!(
            lib.run_io("local.ontog", 0, &mut input, &mut dst).is_err(),
            "variant {i}"
        );
        assert_eq!(input, b"123\n", "variant {i}");
        assert!(dst.is_empty());
    }
}

#[test]
fn a_second_sink_can_make_an_input_free_cycle_reachable() -> io::Result<()> {
    let lab = Lab::new();
    let diagram = include_str!("../../examples/diagram.ontog");
    let arcs = r#"
transitions.relation {
    {state:from}｜{action:apply}｜{event:on}｜{state:to}

    present
    resolve
    ready
    publish

    publish
    verbatim
    done
    stop

    publish
    verbatim
    more
    again

    again
    verbatim
    more
    again

    again
    verbatim
    done
    present
}
"#;
    let source = format!("{diagram}\n{arcs}");
    let mut input = &b"still here"[..];
    let mut dst = vec![];
    assert_eq!(
        lab.source(&source)
            .run_io("local.ontog", 0, &mut input, &mut dst)?
            .writes,
        1
    );
    let sink = "    [geometry:svg]\n    [_put:stdout]";
    let two = source.replace(sink, &format!("{sink}\n\n{sink}"));
    dst.clear();
    let error = lab
        .source(&two)
        .run_io_observed("local.ontog", 0, &mut input, &mut dst, |_, _, _, _| {
            panic!("an invalid plan began to execute")
        })
        .unwrap_err();
    assert!(error.to_string().contains("cycle without input"), "{error}");
    assert!(dst.is_empty());
    assert_eq!(input, b"still here");
    Ok(())
}

#[test]
fn a_weather_record_is_solved_once_then_published_in_order() -> io::Result<()> {
    let mut trace = Vec::new();
    let mut dst = vec![];
    let st = Library::new("examples").run_io_observed(
        "broadcast.ontog",
        42,
        &mut &b"hangzhou\n"[..],
        &mut dst,
        |state, action, event, target| trace.push(format!("{state} {action} {event} {target}")),
    )?;
    assert_eq!(
        trace,
        [
            "collect through-lf boundary terminated",
            "terminated resolve-without-cr ready print",
            "print end-with-lf more print",
            "print end-with-lf done collect",
            "collect through-lf eof stop"
        ]
    );
    assert_eq!((st.reads, st.writes, st.draws, st.solves), (1, 2, 2, 1));
    Ok(())
}

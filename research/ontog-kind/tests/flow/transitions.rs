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

const CONTRACTS: &str = include_str!("../../profile/contracts.ontog");

#[test]
fn a_local_check_can_require_consumption_through_eof() -> io::Result<()> {
    let lab = Lab::new();
    let mut lib = Library::new("examples");
    let echo = lib.verify_flow("echo.ontog")?;
    let mut strengthened = lib.verify_flow("complete.ontog")?;
    assert_eq!(strengthened.checks, 2);
    strengthened.checks -= 1;
    assert_eq!(echo, strengthened);
    let mut dst = vec![];
    lib.run_io("complete.ontog", 42, &mut &b"\xff\n\0"[..], &mut dst)?;
    assert_eq!(dst, b"\xff\n\0");
    assert!(lib.verify_flow("first.ontog").is_ok());
    let mut restricted = lab.source("{first.ontog}\n{exhaust.ontog}\n");
    let mut input = &b"not consumed\n"[..];
    dst.clear();
    let e = restricted
        .run_io("local.ontog", 0, &mut input, &mut dst)
        .unwrap_err();
    assert!(
        e.to_string()
            .contains("additional check failed: premature stop"),
        "{e}"
    );
    assert_eq!(input, b"not consumed\n");
    assert!(dst.is_empty());
    // The only edit: allow 'waiting,0' as an additional legal exit.
    let permission = include_str!("../../examples/exhaust.ontog")
        .replace("    ended\n    0", "    ended\n    0\n\n    waiting\n    0");
    let mut relaxed = lab.source(&format!("{{first.ontog}}\n{permission}"));
    assert_eq!(relaxed.verify_flow("local.ontog")?.checks, 2);
    Ok(())
}

#[test]
fn the_host_graph_cannot_be_weakened_or_hidden_by_local_facts() {
    let lab = Lab::new();
    let fake = CONTRACTS.replace("    sinks\n    none", "    1\n    none");
    let mut lib = lab.source(&format!("{{double.ontog}}\n{fake}"));
    let msg = lib.verify_flow("local.ontog").unwrap_err().to_string();
    assert!(
        msg.contains(
            "present[idle,0] -> publish[publishing,2] -> again[publishing,1] -> present[idle,0]"
        ),
        "{msg}"
    );
    let mut lib = lab.source(&format!("{{squared.ontog}}\n{CONTRACTS}"));
    assert!(lib
        .verify_flow("local.ontog")
        .unwrap_err()
        .to_string()
        .contains("pure flow"));
}

#[test]
fn bogus_balances_or_observations_are_rejected_before_io() {
    let lab = Lab::new();
    let mutations = [
        (
            "diagram",
            CONTRACTS
                .replace("finish\n    1\n    1\n    1", "finish\n    1\n    1\n    0")
                .replace("    idle\n    0", "    idle\n    1"),
            "host contract mismatch",
        ),
        (
            "multimodal",
            CONTRACTS.replace(
                "deliver\n    2\n    sinks\n    1\n    0",
                "deliver\n    2\n    sinks\n    2\n    1",
            ),
            "noncanonical",
        ),
        (
            "broadcast",
            CONTRACTS
                .replace("    span\n", "    temporary\n")
                .replace("    delimiter\n", "    span\n")
                .replace("    temporary\n", "    delimiter\n"),
            "host contract mismatch",
        ),
        (
            "broadcast",
            CONTRACTS.replace(
                "    advance\n    0\n    0\n    0\n    0\n    span",
                "    advance\n    1\n    1\n    0\n    0\n    span",
            ),
            "incomplete contract",
        ),
        (
            "echo",
            CONTRACTS.replace("    0\n    sinks\n    none", "    0\n    2\n    none"),
            "bound violated",
        ),
        (
            "diagram",
            CONTRACTS.replace("finish\n    1\n    1\n    1", "finish\n    1\n    1\n    2"),
            "bound violated",
        ),
        (
            "diagram",
            CONTRACTS.replace("    deliver\n    2", "    deliver\n    1"),
            "host contract mismatch",
        ),
        (
            "echo",
            CONTRACTS.replace("    span\n", "    never\n"),
            "unknown input observation",
        ),
    ];
    for (name, profile, reason) in mutations {
        assert_ne!(profile, CONTRACTS);
        let mut lib = lab.source(&format!("{{{name}.ontog}}\n{profile}"));
        let mut input = &b"hangzhou\n"[..];
        let mut dst = vec![];
        let err = lib
            .run_io("local.ontog", 42, &mut input, &mut dst)
            .unwrap_err();
        assert!(
            err.to_string().contains(reason),
            "{name}: {err} expected {reason}"
        );
        assert_eq!(input, b"hangzhou\n");
        assert!(dst.is_empty());
    }
}

#[test]
fn successful_preflight_does_not_advance_randomness_or_execute_payloads() -> io::Result<()> {
    let lab = Lab::new();
    // Alternate phase names and an additional table must produce the same events.
    let renamed = CONTRACTS
        .replace("waiting", "open")
        .replace("replying", "responding")
        .replace("outcomes.relation", "local-events.relation");
    let mut lib = lab.source(&format!("{{broadcast.ontog}}\n{renamed}"));
    let report = lib.verify_flow("local.ontog")?;
    assert_eq!(
        (
            report.configurations,
            report.transitions,
            report.consuming,
            report.sinks,
            report.checks
        ),
        (6, 10, 4, 2, 2)
    );
    assert_eq!(report, lib.verify_flow("local.ontog")?);
    let mut plain = Library::new("examples");
    for seed in 0..128 {
        let input = b"hangzhou\r\nnanjing\nhangzhou";
        let (mut a, mut b) = (vec![], vec![]);
        let old = plain.run_io("broadcast.ontog", seed, &mut &input[..], &mut a)?;
        let new = lib.run_io("local.ontog", seed, &mut &input[..], &mut b)?;
        assert_eq!(old, new);
        assert_eq!(a, b);
    }
    // Successful verification covers the protocol, not a future weather value.
    let mut out = vec![];
    assert!(lib
        .run_io("local.ontog", 0, &mut &b"unknown\n"[..], &mut out)
        .is_err());
    assert!(out.is_empty());
    Ok(())
}

use ontog_kind::{Args, Library};
use std::collections::BTreeSet;
use std::io::{self, Write};

/// Preserve both the byte stream and the boundaries between published values.
#[derive(Default)]
struct Publications {
    bytes: Vec<u8>,
    ends: Vec<usize>,
}

impl Write for Publications {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.ends.push(self.bytes.len());
        Ok(())
    }
}

#[test]
fn five_publications_share_one_triangle_and_one_solution() -> io::Result<()> {
    let mut pure = Library::new("examples");
    let mut driver = Library::new("examples");
    let page = pure.page("page.ontog", "exercise.relation")?;
    let args = Args::new();
    let order = ["zh", "en", "solution-zh", "solution-en", "svg"];
    let mut choices = BTreeSet::new();

    for seed in 0..256 {
        let mut session = pure.session(seed);
        let mut expected = Vec::new();
        let mut ends = Vec::new();
        for name in order {
            let value = session.project(&page, name, &args)?;
            if name == "svg" {
                assert_eq!(value.media, "image/svg+xml");
                assert!(value
                    .bytes
                    .starts_with(b"<svg xmlns=\"http://www.w3.org/2000/svg\""));
                assert!(value.bytes.ends_with(b"</svg>"));
            } else {
                assert_eq!(value.media, "text/plain");
                assert!(!value.bytes.is_empty());
            }
            expected.extend_from_slice(&value.bytes);
            ends.push(expected.len());
        }
        assert_eq!(session.trace.calls, 1);
        assert_eq!(session.trace.draws.len(), 1);
        assert_eq!(session.trace.solved, ["pythagoras.law"]);
        assert_eq!(session.trace.rendered, order);
        choices.insert(session.trace.draws.clone());

        let mut input = &b"unread"[..];
        let mut output = Publications::default();
        let stats = driver.run_io("multimodal.ontog", seed, &mut input, &mut output)?;
        assert_eq!(input, b"unread");
        assert_eq!((stats.reads, stats.writes), (0, 5));
        assert_eq!((stats.calls, stats.draws, stats.solves), (1, 1, 1));
        assert_eq!(output.ends, ends, "publication boundaries at seed {seed}");
        assert_eq!(output.bytes, expected, "ordered output at seed {seed}");
    }
    assert_eq!(choices.len(), 4);
    Ok(())
}

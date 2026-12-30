//! Compare flat and shared sequences on exactly the same Metamath source.
//! The proof can derive the large input twice or read a single Z save.
use super::measure;
use serde_json::{json, Value};
use std::{hint::black_box, io::Result};

const LOOKUPS: usize = 128;
const LAST_FLAT: usize = 14;
const LAST_RENDER: usize = 20;

struct Case {
    depth: usize,
    saved: bool,
    tokens: usize,
    bytes: usize,
    nodes: usize,
    text: String,
}

impl Case {
    fn new(depth: usize, saved: bool) -> Self {
        let side = format!("A{}", "B".repeat(depth));
        let body = if saved {
            format!("{side}ZDC")
        } else {
            format!("{side}{side}C")
        };
        let text = format!(
            "$c wff A $. $v x $. fx $f wff x $. a $a wff A $. dup $a wff x x $. \
             ${{ hx $e wff x $. drop $a wff A $. $}} test $p wff A $= ( a dup drop ) {body} $."
        );
        Self {
            depth,
            saved,
            text,
            tokens: 1 + (1usize << depth),
            bytes: 3 + (2usize << depth),
            nodes: body.len() - usize::from(saved),
        }
    }

    fn check_contents(&self, text: &str) {
        assert_eq!(text.len(), self.bytes);
        assert!(text.starts_with("wff"));
        assert!(text.as_bytes()[3..]
            .chunks_exact(2)
            .all(|pair| pair == b" A"));
    }

    fn flat(&self) -> Result<Value> {
        assert!(self.depth <= LAST_FLAT);
        let (m, load) = measure(|| {
            ontog_m04::Machine::from_mm("../m04/target/deployment", "examples", &self.text)
        })?;
        let check = |r: &ontog_m04::Report| {
            assert!(r.valid, "M0.4 depth {}: {}", self.depth, r.reason);
            assert_eq!(r.nodes.rows.len(), self.nodes);
            assert_eq!(r.reads.rows.len(), usize::from(self.saved));
            assert_eq!(r.nodes.rows[self.nodes - 1][4], "wff A");
            assert_eq!(r.nodes.rows[self.nodes - 2][4].len(), self.bytes);
        };
        let (r, verify) = measure(|| m.verify("test"))?;
        check(&r);
        drop(r);
        for _ in 0..3 {
            check(&m.verify("test")?);
        }
        let (r, warm) = measure(|| m.verify("test"))?;
        check(&r);
        self.check_contents(&r.nodes.rows[self.nodes - 2][4]);
        Ok(
            json!({"engine":"m04","load":load,"verify":verify,"warm":warm,
                  "unique_nodes":null,"lookup":null,"trace":null,"render":null}),
        )
    }

    fn shared(&self) -> Result<Value> {
        let (m, load) =
            measure(|| ontog_m05::Machine::from_mm("target/deployment", "examples", &self.text))?;
        // The final step consumes two copies of the large formula. Node
        // identifiers start at one. The intermediate is immediately before it.
        let node = self.nodes - 1;
        let check = |r: &ontog_m05::Report| -> Result<()> {
            assert!(r.valid, "M0.5 depth {}: {}", self.depth, r.reason);
            assert_eq!(r.nodes.rows.len(), self.nodes);
            assert_eq!(r.len(node)?, self.tokens);
            assert_eq!(r.len(self.nodes)?, 2);
            Ok(())
        };
        let (r, verify) = measure(|| m.verify("test"))?;
        check(&r)?;
        let unique = r.unique_nodes();
        drop(r);
        for _ in 0..3 {
            check(&m.verify("test")?)?;
        }
        let (r, warm) = measure(|| m.verify("test"))?;
        check(&r)?;
        assert_eq!(r.unique_nodes(), unique);

        // One batch to reduce clock overhead. Do this before rendering.
        let (last, lookup) = measure(|| {
            let mut last = "";
            for _ in 0..LOOKUPS {
                last = black_box(r.token(black_box(node), black_box(self.tokens - 1))?);
            }
            Ok(last)
        })?;
        assert_eq!(last, "A");
        assert_eq!(r.token(node, 0)?, "wff");
        assert_eq!(r.render(self.nodes, 2)?, "wff A");
        let (path, trace) = measure(|| r.trace(node, self.tokens - 1))?;
        assert_eq!(path.rows.len(), self.depth + 1 + usize::from(self.saved));
        assert_eq!(path.rows.last().unwrap()[2], "a");
        assert_eq!(path.rows[0][3] == "recall", self.saved);
        assert!(path
            .rows
            .iter()
            .filter(|r| r[3] == "argument")
            .all(|r| r[4] == "2"));
        assert_eq!(unique, self.depth + 2);
        assert_eq!(
            r.expansions.rows.iter().filter(|x| x[4] == "reuse").count(),
            if self.saved { 0 } else { self.depth + 1 }
        );
        drop(path);
        let render = if self.depth <= LAST_RENDER {
            let (text, cost) = measure(|| r.render(node, self.tokens))?;
            self.check_contents(&text);
            Some(cost)
        } else {
            None
        };
        Ok(
            json!({"engine":"m05","load":load,"verify":verify,"warm":warm,
                  "unique_nodes":unique,"lookup":lookup,"trace":trace,"render":render}),
        )
    }
}

pub fn run() -> Result<()> {
    assert!(
        usize::BITS >= 64,
        "the largest logical length needs 64-bit usize"
    );
    let mut depths = [0, 4, 8, 12, 14, 20, 40, 60];
    for round in 0usize..=7 {
        for &depth in &depths {
            for i in 0..2 {
                let c = Case::new(depth, (round + i) % 2 == 0);
                for j in 0..2 {
                    let flat = (round + j) % 2 == 0;
                    if flat && depth > LAST_FLAT {
                        continue;
                    }
                    let mut record = if flat { c.flat()? } else { c.shared()? };
                    if round != 0 {
                        record["round"] = json!(round);
                        record["depth"] = json!(depth);
                        record["saved"] = json!(c.saved);
                        record["input_bytes"] = json!(c.text.len());
                        record["nodes"] = json!(c.nodes);
                        record["tokens"] = json!(c.tokens);
                        record["formula_bytes"] = json!(c.bytes);
                        record["lookup_batch"] = json!(if flat { 0 } else { LOOKUPS });
                        println!("{record}");
                    }
                }
            }
        }
        depths.rotate_left(3);
    }
    Ok(())
}

//! Compile ordinary WD1 facts into a finite, checked transition relation.
//! Strategy names, event routes and framing constants belong to the profile.
use crate::{bad, source, Module};
use ontog_wd1::Table;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    sync::OnceLock,
};

type Tables = BTreeMap<String, Table>;

fn profile(m: &Module, table: &str) -> io::Result<Table> {
    if m.contains(table)? {
        return m.facts(table);
    }
    static DEFAULT: OnceLock<io::Result<Tables>> = OnceLock::new();
    let defaults = DEFAULT
        .get_or_init(|| {
            source::parse(include_str!("../../profile/streams.ontog"))?
                .definitions
                .into_iter()
                .map(|(name, text)| {
                    let value = Table::parse(&name, &text)?;
                    Ok((name, value))
                })
                .collect()
        })
        .as_ref()
        .map_err(|e| bad(e.to_string()))?;
    defaults
        .get(table)
        .cloned()
        .ok_or_else(|| bad(format!("missing profile {table}")))
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Action {
    Get { until: Option<u8>, limit: usize },
    Resolve { trim: Option<u8> },
    Put { append: Option<u8> },
}
impl Action {
    fn events(self) -> &'static [&'static str] {
        match self {
            Self::Get { until: None, .. } => &["piece", "eof"],
            Self::Get { .. } => &["piece", "boundary", "tail", "eof"],
            Self::Resolve { .. } => &["ready"],
            Self::Put { .. } => &["more", "done"],
        }
    }
}

fn actions(module: &Module) -> io::Result<BTreeMap<String, Action>> {
    let mut out = BTreeMap::new();
    for (name, parameter) in [
        ("reads.schemeta", "until"),
        ("projections.schemeta", "trim"),
        ("writes.schemeta", "append"),
    ] {
        let rows = profile(module, name)?;
        for key in rows.column("name")? {
            let get = |r| rows.one(&[("name", key)], r);
            let byte = match get(parameter)? {
                "none" => None,
                v => Some(
                    v.parse::<u8>()
                        .map_err(|_| bad(format!("invalid byte {v} in {key}")))?,
                ),
            };
            let action = match parameter {
                "until" => {
                    let limit = get("limit")?
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=MAX_RECORD).contains(n))
                        .ok_or_else(|| bad(format!("invalid receive limit in {key}")))?;
                    Action::Get { until: byte, limit }
                }
                "trim" => Action::Resolve { trim: byte },
                _ => Action::Put { append: byte },
            };
            if out.insert(key.into(), action).is_some() {
                return Err(bad(format!("ambiguous action {key}")));
            }
        }
    }
    Ok(out)
}

// Host resource ceiling, independent of a profile's chosen record size.
const MAX_RECORD: usize = 16 * 1024 * 1024;
pub(super) struct Step {
    pub action: Action,
    pub name: String,
    pub operation: String,
    pub next: BTreeMap<String, Option<usize>>,
}
pub(super) struct Machine {
    pub start: usize,
    pub steps: Vec<Step>,
}
pub(super) struct Driver {
    pub machine: Option<Machine>,
    pub input: String,
    pub output: String,
}

impl Driver {
    pub fn compile(module: &Module, mode: &str) -> io::Result<Self> {
        let drivers = profile(module, "drivers.schemeta")?;
        let find = |key| drivers.one(&[("mode", mode)], key);
        let (start, input, output) = (find("start")?, find("input")?, find("output")?);
        let machine = if start == "pure" {
            if input != "none" || output != "none" {
                return Err(bad("pure interface cannot grant I/O"));
            }
            None
        } else {
            if !matches!(input, "text" | "bytes" | "none")
                || !matches!(output, "text" | "bytes" | "any")
            {
                return Err(bad("unknown I/O representation"));
            }
            Some(Machine::compile(module, start)?)
        };
        Ok(Self {
            machine,
            input: input.into(),
            output: output.into(),
        })
    }
    pub fn pure(&self) -> bool {
        self.machine.is_none()
    }
    pub fn reads(&self) -> bool {
        self.input != "none"
    }
}

impl Machine {
    fn compile(m: &Module, start: &str) -> io::Result<Self> {
        let vocabulary = actions(m)?;
        let arcs = profile(m, "transitions.relation")?;
        let mut states = BTreeMap::new();
        let mut steps: Vec<Step> = Vec::new();
        let mut edges = Vec::new();
        let cols = |k| arcs.column(k);
        for (((from, op), on), to) in cols("from")?
            .into_iter()
            .zip(cols("apply")?)
            .zip(cols("on")?)
            .zip(cols("to")?)
        {
            if from == "stop" {
                return Err(bad("a terminal cannot have outgoing edges"));
            }
            let action = *vocabulary
                .get(op)
                .ok_or_else(|| bad(format!("unknown action {op}")))?;
            let idx = *states.entry(from).or_insert_with(|| {
                steps.push(Step {
                    action,
                    name: from.into(),
                    operation: op.into(),
                    next: BTreeMap::new(),
                });
                steps.len() - 1
            });
            if steps[idx].operation != op || !action.events().contains(&on) {
                return Err(bad(format!(
                    "conflicting action or event at {from}: {op}/{on}"
                )));
            }
            edges.push((idx, on, to));
        }
        let lookup = |key: &str| {
            states
                .get(key)
                .copied()
                .ok_or_else(|| bad(format!("unknown state {key}")))
        };
        for (idx, on, to) in edges {
            let target = if to == "stop" {
                None
            } else {
                Some(lookup(to)?)
            };
            let step = &mut steps[idx];
            if step.next.insert(on.into(), target).is_some() {
                return Err(bad(format!("ambiguous transition {} / {on}", step.name)));
            }
        }
        for step in &steps {
            for event in step.action.events() {
                if !step.next.contains_key(*event) {
                    return Err(bad(format!("missing {} / {event}", step.name)));
                }
            }
        }
        Ok(Self {
            start: lookup(start)?,
            steps,
        })
    }

    // Abstract resources at entry to an action. A pending queue must be drained,
    // empty EOF cannot drive another read, and a partial payload cannot vanish.
    pub(super) fn check(&self, reads: bool, text_output: bool, sinks: usize) -> io::Result<()> {
        use Action::*;
        #[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
        enum Resource {
            Empty,
            Partial,
            Record,
            Queue(usize),
            End,
        }
        use Resource::*;
        let mut todo = vec![(Some(self.start), Empty)];
        let mut checked = BTreeSet::new();
        while let Some((target, r)) = todo.pop() {
            let Some(idx) = target else {
                if !matches!(r, End | Empty) {
                    return Err(bad("premature stop with live data"));
                }
                continue;
            };
            if !checked.insert((idx, r)) {
                // Without input the next event is determined by the queue
                // length. Revisiting a configuration would repeat forever.
                if !reads {
                    return Err(bad("cycle without input progress"));
                }
                continue;
            }
            let step = &self.steps[idx];
            let next = |event: &str| step.next[event];
            match (step.action, r) {
                (Get { until, .. }, Empty | Partial)
                    if reads && (r == Empty || until.is_some()) =>
                {
                    todo.push((next("piece"), Partial));
                    todo.push(if r == Empty {
                        (next("eof"), End)
                    } else {
                        (next("tail"), Record)
                    });
                    if until.is_some() {
                        todo.push((next("boundary"), Record));
                    }
                }
                (Resolve { .. }, Partial | Record) | (Resolve { .. }, Empty)
                    if r != Empty || !reads =>
                {
                    todo.push((next("ready"), Queue(sinks)));
                }
                (Put { append }, Queue(n)) if n > 0 => {
                    if text_output && append.is_some_and(|b| !b.is_ascii()) {
                        return Err(bad(format!("non-UTF-8 suffix at {}", step.name)));
                    }
                    todo.push(if n > 1 {
                        (next("more"), Queue(n - 1))
                    } else {
                        (next("done"), Empty)
                    });
                }
                _ => return Err(bad(format!("illegal resource use at {}", step.name))),
            }
        }
        Ok(())
    }
}

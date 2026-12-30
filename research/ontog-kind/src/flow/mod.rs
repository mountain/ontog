//! One result of a pure module may supply another module's named input.
//! Native effects occur only in the host's ordered stream driver.
mod plan;
mod stream;
use crate::{bad, Args, Session, Value};
use std::{collections::BTreeMap, io};
pub use stream::Stats;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Program,
    Once,
    Lines,
    Chunks,
}
impl Mode {
    fn streaming(self) -> bool {
        matches!(self, Self::Lines | Self::Chunks)
    }
    fn accepts(self, kind: &str) -> bool {
        match self {
            Self::Chunks => kind == "bytes",
            Self::Lines => kind == "text",
            Self::Once => true,
            Self::Program => false,
        }
    }
}
struct Endpoint {
    actor: String,
    port: String,
    reading: &'static str,
}
// Ports transport a value, never executable source. Byte edges carry the
// existing allocation through nested programs, without a UTF-8 round trip.
pub(crate) type Values = BTreeMap<String, Value>;
pub(crate) struct Plan {
    modules: BTreeMap<String, String>,
    mode: Mode,
    inputs: BTreeMap<String, &'static str>,
    outputs: BTreeMap<String, Endpoint>,
    effects: Vec<Endpoint>,
    wires: BTreeMap<String, Vec<(String, Endpoint)>>,
}

impl Plan {
    pub(super) fn project(
        &self,
        s: &mut Session,
        scope: &str,
        key: &str,
        reading: &str,
        args: &Args,
    ) -> io::Result<Value> {
        if self.inputs.values().any(|r| *r != "text") {
            return Err(bad("text arguments cannot supply byte inputs"));
        }
        let fields = args
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    Value {
                        media: "text/plain".into(),
                        bytes: v.as_bytes().into(),
                    },
                )
            })
            .collect();
        self.evaluate(s, scope, key, reading, &fields)
    }
    fn evaluate(
        &self,
        s: &mut Session,
        scope: &str,
        key: &str,
        reading: &str,
        args: &Values,
    ) -> io::Result<Value> {
        if self.mode != Mode::Program {
            return Err(bad("I/O requires an explicit run_io host"));
        }
        let src = self
            .outputs
            .get(key)
            .ok_or_else(|| bad(format!("unknown flow output {key}")))?;
        if src.reading != reading {
            return Err(bad("incompatible flow output"));
        }
        if !self.inputs.keys().eq(args.keys()) {
            return Err(bad(format!("expected inputs {:?}", self.inputs)));
        }
        if let Some(previous) = s.bindings.get(scope) {
            if previous != args {
                return Err(bad(format!("conflicting inputs for {scope}")));
            }
        } else {
            s.bindings.insert(scope.into(), args.clone());
        }
        self.resolve(s, scope, src, args, None)
    }

    fn resolve(
        &self,
        s: &mut Session,
        scope: &str,
        src: &Endpoint,
        args: &Values,
        record: Option<&Value>,
    ) -> io::Result<Value> {
        if src.actor == "_get" {
            return record.cloned().ok_or_else(|| bad("missing native record"));
        }
        if src.actor == "input" {
            return Ok(args[&src.port].clone());
        }
        let child = format!("{scope}/{}", src.actor);
        let inputs = if let Some(data) = s.bindings.get(&child) {
            data.clone()
        } else {
            let mut data = Values::new();
            for (key, edge) in &self.wires[&src.actor] {
                data.insert(key.clone(), self.resolve(s, scope, edge, args, record)?);
            }
            s.bindings.insert(child.clone(), data.clone());
            data
        };
        let name = &self.modules[&src.actor];
        if let Some(plan) = s.library.plans.get(name).cloned() {
            return plan.evaluate(s, &child, &src.port, src.reading, &inputs);
        }
        // WD1 leaf inputs are typed strings. Their static signatures already
        // exclude byte edges. Bind as data and never parse the value as source.
        let mut text = Args::new();
        for (key, value) in inputs {
            let value =
                std::str::from_utf8(&value.bytes).map_err(|_| bad("invalid text binding"))?;
            text.insert(key, value.into());
        }
        s.invoke(name, &child, &src.port, src.reading, &text)
    }
}

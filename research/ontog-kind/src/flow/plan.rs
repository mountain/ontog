//! Flow tables are WD1 facts. Resolve and check the whole static interface
//! before the host grants either capability. This pass performs no draws.
use super::{machine::Driver, Endpoint, Plan};
use crate::{bad, module::Input, source::valid_atom, Library, Module};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    rc::Rc,
};

impl Endpoint {
    fn parse(s: &str) -> io::Result<Self> {
        let slot = |open, close| s.strip_prefix(open).and_then(|s| s.strip_suffix(close));
        let (inside, reading) = if let Some(slot) = slot('{', '}') {
            (slot, "text")
        } else if let Some(slot) = slot('[', ']') {
            (slot, "bytes")
        } else {
            return Err(bad(format!("expected a port, found {s}")));
        };
        let (actor, port) = inside
            .split_once(':')
            .ok_or_else(|| bad(format!("missing port in {s}")))?;
        if !(valid_atom(actor) || matches!(actor, "_get" | "_put")) || !valid_atom(port) {
            return Err(bad(format!("invalid port {s}")));
        }
        Ok(Self {
            actor: actor.into(),
            port: port.into(),
            reading,
        })
    }
    fn internal(&self) -> bool {
        !matches!(self.actor.as_str(), "input" | "output" | "_get" | "_put")
    }
}

struct Interface {
    inputs: BTreeMap<String, (bool, &'static str)>, // required, representation
    outputs: BTreeMap<String, String>,
}

impl Library {
    pub(crate) fn plan(&mut self, name: &str) -> io::Result<Rc<Plan>> {
        self.compile(name, &mut BTreeSet::new())
    }
    fn compile(&mut self, name: &str, active: &mut BTreeSet<String>) -> io::Result<Rc<Plan>> {
        if active.len() >= 64 || !active.insert(name.to_string()) {
            return Err(bad(format!("recursive or too deep flow: {name}")));
        }
        if let Some(compiled) = self.plans.get(name) {
            active.remove(name);
            return Ok(compiled.clone());
        }
        let source = self.load(name)?;
        if source.contract().is_ok() {
            return Err(bad("ambiguous flow and ordinary program entry"));
        }
        let plan = Rc::new(Plan::compile(self, &source, active)?);
        active.remove(name);
        self.plans.insert(name.into(), plan.clone());
        Ok(plan)
    }

    fn interface(&mut self, name: &str, active: &mut BTreeSet<String>) -> io::Result<Interface> {
        let module = self.load(name)?;
        if module.contains("flow.schemeta")? {
            let sub = self.compile(name, active)?;
            if !sub.driver.pure() {
                return Err(bad("cannot nest an effectful program"));
            }
            return Ok(Interface {
                inputs: sub
                    .inputs
                    .iter()
                    .map(|(k, r)| (k.clone(), (true, *r)))
                    .collect(),
                outputs: sub
                    .outputs
                    .iter()
                    .map(|(k, v)| (k.clone(), v.reading.into()))
                    .collect(),
            });
        }
        let io = module.contract()?;
        Ok(Interface {
            inputs: io
                .inputs
                .iter()
                .map(|(k, slot)| (k.clone(), (matches!(slot, Input::Bind(..)), "text")))
                .collect(),
            outputs: io
                .outputs
                .iter()
                .map(|(k, v)| (k.clone(), v.reading.clone()))
                .collect(),
        })
    }
}
impl Plan {
    fn compile(
        lib: &mut Library,
        module: &Module,
        active: &mut BTreeSet<String>,
    ) -> io::Result<Self> {
        let profile = module.facts("flow.schemeta")?;
        let driver = Driver::compile(module, profile.one(&[], "mode")?)?;
        let pure = driver.pure();
        let links = module.facts(profile.one(&[], "entry")?)?;
        let mut aliases = BTreeMap::new();
        if profile.keys.iter().any(|(_, r)| r == "instances") {
            let names = module.facts(profile.one(&[], "instances")?)?;
            for actor in names.column("name")? {
                let file = names.one(&[("name", actor)], "source")?;
                if !valid_atom(actor)
                    || matches!(actor, "input" | "output")
                    || !crate::module::module_name(file)
                {
                    return Err(bad(format!("bad instance {actor} or source {file}")));
                }
                aliases.insert(actor.to_string(), file.to_string());
            }
        }
        let mut plan = Plan {
            proof: Default::default(),
            modules: Default::default(),
            driver,
            inputs: Default::default(),
            outputs: Default::default(),
            effects: vec![],
            wires: Default::default(),
        };
        let mut actors = BTreeMap::new();

        for (from, to) in links.column("from")?.iter().zip(links.column("to")?) {
            let src = Endpoint::parse(from)?;
            let dst = Endpoint::parse(to)?;
            if src.reading != dst.reading {
                return Err(bad(format!("representation mismatch {from} to {to}")));
            }
            for endpoint in [&src, &dst] {
                if endpoint.internal() && !actors.contains_key(&endpoint.actor) {
                    let name = aliases
                        .remove(&endpoint.actor)
                        .unwrap_or_else(|| format!("{}.ontog", endpoint.actor));
                    let interface = lib.interface(&name, active)?;
                    plan.modules.insert(endpoint.actor.clone(), name);
                    actors.insert(endpoint.actor.clone(), interface);
                }
            }
            match src.actor.as_str() {
                "_get"
                    if plan.driver.reads()
                        && src.port == "stdin"
                        && plan.driver.input == src.reading =>
                {
                    ()
                }
                "input" if pure => {
                    if plan
                        .inputs
                        .insert(src.port.clone(), src.reading)
                        .is_some_and(|r| r != src.reading)
                    {
                        return Err(bad(format!("conflicting representations for {from}")));
                    }
                }
                _ if src.internal() => {
                    let interface = &actors[&src.actor];
                    if interface.outputs.get(&src.port).map(String::as_str) != Some(src.reading) {
                        return Err(bad(format!("unknown or mistyped output {from}")));
                    }
                }
                _ => return Err(bad(format!("not a source in this reading: {from}"))),
            }
            match dst.actor.as_str() {
                "_put"
                    if !pure
                        && dst.port == "stdout"
                        && (plan.driver.output == "any" || plan.driver.output == dst.reading) =>
                {
                    // A sequence of occurrences, even if the rows are identical.
                    plan.effects.push(src);
                }
                "output" if pure => {
                    if plan.outputs.insert(dst.port, src).is_some() {
                        return Err(bad(format!("duplicate output {to}")));
                    }
                }
                _ if dst.internal() => {
                    if !actors[&dst.actor]
                        .inputs
                        .get(&dst.port)
                        .is_some_and(|(_, r)| *r == dst.reading)
                    {
                        return Err(bad(format!("unknown or mistyped input {to}")));
                    }
                    let wires = plan.wires.entry(dst.actor).or_default();
                    if wires.iter().any(|(key, _)| *key == dst.port) {
                        return Err(bad(format!("multiple producers for {to}")));
                    }
                    wires.push((dst.port, src));
                }
                _ => return Err(bad(format!("not a target in this reading: {to}"))),
            }
        }
        if plan.outputs.is_empty() && plan.effects.is_empty() {
            return Err(bad("no output"));
        }
        for (name, interface) in &actors {
            let wires = plan.wires.entry(name.clone()).or_default();
            for (k, (required, _)) in &interface.inputs {
                if *required && !wires.iter().any(|(column, _)| column == k) {
                    return Err(bad(format!("missing required input {name}:{k}")));
                }
            }
        }
        let mut checked = BTreeMap::new();
        for name in actors.keys() {
            plan.check(name, &mut BTreeSet::new(), &mut checked)?;
        }
        if plan.driver.reads()
            && !plan
                .effects
                .iter()
                .any(|e| e.actor == "_get" || checked[&e.actor].0)
        {
            return Err(bad("stream has no input reachable from an output"));
        }
        if let Some(machine) = &mut plan.driver.machine {
            plan.proof = machine.verify(
                module,
                &plan.driver.input,
                &plan.driver.output,
                plan.effects.len(),
            )?;
            // The executable proof now owns all reachable successors.
            for step in &mut machine.steps {
                step.next.clear();
            }
        } else if module.contains("verification.schemeta")? {
            return Err(bad(
                "a pure flow cannot request an I/O verification profile",
            ));
        }
        Ok(plan)
    }

    // Track whether a data dependency reaches stdin, and bound recursion even
    // when a long shared suffix has already been checked from another output.
    fn check(
        &self,
        actor: &str,
        visiting: &mut BTreeSet<String>,
        checked: &mut BTreeMap<String, (bool, usize)>,
    ) -> io::Result<(bool, usize)> {
        if let Some(&answer) = checked.get(actor) {
            return Ok(answer);
        }
        if visiting.len() >= 64 || !visiting.insert(actor.into()) {
            return Err(bad(format!("cycle or excessive depth at {actor}")));
        }
        let (mut input, mut depth) = (false, 1);
        for (_, src) in &self.wires[actor] {
            if src.internal() {
                let (reads, h) = self.check(&src.actor, visiting, checked)?;
                input |= reads;
                depth = depth.max(h + 1);
            } else {
                input |= src.actor == "_get"
            }
        }
        if depth > 64 {
            return Err(bad("flow exceeds 64 steps"));
        }
        visiting.remove(actor);
        checked.insert(actor.into(), (input, depth));
        Ok((input, depth))
    }
}

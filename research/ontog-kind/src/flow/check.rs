//! Verify the product of a control relation and a bounded resource relation.
//! This pass owns no handles, session, bindings, data values or random generator.
use super::machine::{builtin, profile, Machine, Signal};
use crate::{bad, Library, Module};
use ontog_wd1::Table;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Verification {
    /// Reachable nonterminal configurations of the host contract.
    pub configurations: usize,
    pub transitions: usize,
    pub consuming: usize,
    pub sinks: usize,
    /// The mandatory check plus any additional module check.
    pub checks: usize,
}

impl Library {
    /// Check, then cache the same immutable plan used by run_io.
    pub fn verify_flow(&mut self, name: &str) -> io::Result<Verification> {
        Ok(self.plan(name)?.proof.report)
    }
}

// Project by role, preserving fact boundaries even for reordered columns.
fn rows<'a, const N: usize>(t: &'a Table, keys: [&str; N]) -> io::Result<Vec<[&'a str; N]>> {
    let mut indices = [0; N];
    for (i, k) in keys.iter().enumerate() {
        indices[i] = t
            .keys
            .iter()
            .position(|(_, r)| r == k)
            .ok_or_else(|| bad(format!("missing contract column {k}")))?;
    }
    Ok(t.rows
        .iter()
        .map(|r| indices.map(|i| r[i].as_str()))
        .collect())
}

#[derive(Clone, Copy)]
struct Charge {
    least: usize,
    most: usize,
    take: usize,
    give: usize,
    input: Signal,
}

#[derive(Default)]
pub(super) struct Proof {
    report: Verification,
    pub code: Vec<Instruction>,
}
pub(super) struct Instruction {
    pub step: usize,
    pub count: usize,
    // One successor per possible host signal, in the order of Signal.
    pub routes: Vec<(String, Option<usize>)>,
}

impl Machine {
    pub(super) fn verify(
        &self,
        module: &Module,
        input: &str,
        output: &str,
        sinks: usize,
    ) -> io::Result<Proof> {
        // Never let the program redefine the host. Its own relation can
        // impose further obligations, never replace a successful host proof.
        let mut proof = self.prove(&builtin, input, output, sinks, None)?;
        if module.contains("verification.schemeta")? {
            self.prove(&|t| profile(module, t), input, output, sinks, Some(&proof))
                .map_err(|e| bad(format!("additional check failed: {e}")))?;
            proof.report.checks += 1;
        }
        Ok(proof)
    }

    fn prove(
        &self,
        load: &dyn Fn(&str) -> io::Result<Table>,
        input: &str,
        output: &str,
        sinks: usize,
        host: Option<&Proof>,
    ) -> io::Result<Proof> {
        let meta = load("verification.schemeta")?;
        let select = |field| meta.one(&[("input", input)], field);
        let initial = select("start")?;
        let actions = load(select("actions")?)?;
        let costs = load(select("costs")?)?;
        let stops = load(select("stops")?)?;
        let number = |n: &str| {
            if n == "sinks" {
                Ok(sinks)
            } else {
                n.parse::<usize>()
                    .map_err(|_| bad(format!("bad amount {n}")))
            }
        };
        let mut prices = BTreeMap::new();
        for [name, lo, hi, take, give, input] in
            rows(&costs, ["name", "least", "most", "take", "give", "input"])?
        {
            let charge = Charge {
                least: number(lo)?,
                most: number(hi)?,
                take: number(take)?,
                give: number(give)?,
                input: match input {
                    "none" => Signal::None,
                    "span" => Signal::Span,
                    "delimiter" => Signal::Delimiter,
                    _ => return Err(bad(format!("unknown input observation {input}"))),
                },
            };
            // Native steps have a single direction. A compensating pair
            // could otherwise hide an invented spend in a net balance.
            if charge.take > 0 && charge.give > 0 {
                return Err(bad(format!("noncanonical spend and production in {name}")));
            }
            if prices.insert(name, charge).is_some() {
                return Err(bad(format!("duplicate cost {name}")));
            }
        }
        let mut rules = BTreeMap::new();
        let mut events = BTreeMap::new();
        for [before, op, event, after, cost] in
            rows(&actions, ["before", "apply", "on", "after", "effect"])?
        {
            let price = *prices
                .get(cost)
                .ok_or_else(|| bad(format!("missing cost {cost}")))?;
            rules
                .entry((op, before))
                .or_insert_with(Vec::new)
                .push((event, after, price));
            events.entry(op).or_insert_with(BTreeSet::new).insert(event);
        }
        let mut settled = BTreeSet::new();
        for [resource, n] in rows(&stops, ["at", "left"])? {
            settled.insert((resource, number(n)?));
        }
        for step in &self.steps {
            let required = events
                .get(step.action.interface().0)
                .ok_or_else(|| bad(format!("no contract for {}", step.operation)))?;
            if !step
                .next
                .keys()
                .map(String::as_str)
                .eq(required.iter().copied())
            {
                return Err(bad(format!(
                    "event mismatch at {}, expected {required:?}",
                    step.name
                )));
            }
        }

        // Intern reachable configurations only. Emit the residual program
        // as we prove it, so execution cannot pick a different branch.
        let start = (self.start, initial, 0, 0usize);
        let mut states = vec![start];
        let mut ids = BTreeMap::from([(start, 0)]);
        let mut code = vec![];
        let mut report = Verification {
            sinks,
            checks: 1,
            ..Default::default()
        };
        while code.len() < states.len() {
            let (i, r, n, anchor) = states[code.len()];
            let step = &self.steps[i];
            let (kind, signals) = step.action.interface();
            let mut routes = BTreeMap::new();
            if !step.action.supports(output) {
                return Err(bad(format!("incompatible output at {}", step.name)));
            }
            for &(event, after, cost) in rules.get(&(kind, r)).into_iter().flatten() {
                if !(cost.least..=cost.most).contains(&n) {
                    continue;
                }
                let left = n
                    .checked_sub(cost.take)
                    .and_then(|n| n.checked_add(cost.give))
                    .filter(|n| *n <= sinks)
                    .ok_or_else(|| {
                        bad(format!("resource bound violated at {}[{r},{n}]", step.name))
                    })?;
                // A local refinement may split a phase, but must follow the
                // same observable edge and balance, including on termination.
                let next_anchor = if let Some(base) = host {
                    let route = base.code[anchor].routes.get(cost.input as usize);
                    let Some((label, to)) = route else {
                        return Err(bad("unknown host signal"));
                    };
                    if label != event || to.map_or(0, |j| base.code[j].count) != left {
                        return Err(bad(format!(
                            "host contract mismatch at {} / {event}",
                            step.name
                        )));
                    }
                    to.unwrap_or(0)
                } else {
                    0
                };
                let target = if let Some(pc) = step.next[event] {
                    let next = (pc, after, left, next_anchor);
                    Some(*ids.entry(next).or_insert_with(|| {
                        states.push(next);
                        states.len() - 1
                    }))
                } else {
                    if left != 0 || !settled.contains(&(after, left)) {
                        return Err(bad(format!(
                            "premature stop after {} / {event} with {after}[{left}]",
                            step.name
                        )));
                    }
                    None
                };
                if routes
                    .insert(cost.input, (event.to_string(), target))
                    .is_some()
                {
                    return Err(bad(format!(
                        "ambiguous observation at {}[{r},{n}]",
                        step.name
                    )));
                }
            }
            if !routes.keys().copied().eq(signals.iter().copied()) {
                return Err(bad(format!(
                    "unmet precondition or incomplete contract at {}[{r},{n}] / {}",
                    step.name, step.operation
                )));
            }
            report.transitions += routes.len();
            report.consuming += routes.len() - 1;
            code.push(Instruction {
                step: i,
                count: n,
                routes: routes.into_values().collect(),
            });
        }
        report.configurations = code.len();

        // The sole non-consuming edge out of each configuration is slot
        // zero. Check this functional graph from every reachable vertex.
        let mut seen = vec![None; code.len()];
        for start in 0..code.len() {
            let mut pc = Some(start);
            let mut path = Vec::new();
            while let Some(j) = pc {
                if seen[j] == Some(start) {
                    let witness = path
                        .into_iter()
                        .skip_while(|k| *k != j)
                        .chain([j])
                        .map(|k| {
                            let (i, r, n, _) = states[k];
                            format!("{}[{r},{n}]", self.steps[i].name)
                        })
                        .collect::<Vec<_>>()
                        .join(" -> ");
                    return Err(bad(format!("cycle without input progress: {witness}")));
                }
                if seen[j].is_some() {
                    break;
                }
                seen[j] = Some(start);
                path.push(j);
                pc = code[j].routes[Signal::None as usize].1;
            }
        }
        Ok(Proof { code, report })
    }
}

use super::*;
use ontog_m01::{Binding, Work as BindingWork};
use std::borrow::Cow;

/// The two sites at which a verifier demands extensional equality.
#[derive(Clone, Copy, Debug)]
pub enum Site<'a> {
    Premise {
        label: &'a str,
        consumer: usize,
        slot: usize,
        producer: usize,
    },
    Claim {
        label: &'a str,
        producer: usize,
    },
}

/// Trusted value representation for the same frame checks. Stack entries
/// are either full strings (the default) or request-local immutable handles.
pub trait Expressions {
    /// None keeps the original equality on text or canonical handles.
    fn compare(
        &mut self,
        _site: Site<'_>,
        _expected: &str,
        _received: &str,
    ) -> Result<Option<bool>> {
        Ok(None)
    }
    fn literal(&mut self, text: &str) -> Result<String> {
        Ok(text.to_owned())
    }
    fn start(&mut self, _node: usize, _origins: &[usize], _parameters: &Table) -> Result<()> {
        Ok(())
    }
    /// A checked value may summarize the variables of an image for $d.
    fn evidence<'a>(&mut self, entry: &'a str, _distinct: bool) -> Result<Cow<'a, str>> {
        Ok(Cow::Borrowed(entry))
    }
    fn expand(
        &mut self,
        sub: &Substitution,
        pattern: &str,
        binding: &Binding<'_>,
        _entries: &Table,
    ) -> Result<String> {
        sub.expand(pattern, binding)
    }
    fn mismatch(&mut self, r: &mut Report, lhs: &str, rhs: &str) -> Result<()> {
        r.annotate("expected", lhs);
        r.annotate("received", rhs);
        let mut x = lhs.split_ascii_whitespace();
        let mut y = rhs.split_ascii_whitespace();
        for n in 0.. {
            let (a, b) = (x.next(), y.next());
            if a != b {
                r.annotate("position", n);
                if let Some(v) = a {
                    r.annotate("expected-token", v);
                }
                if let Some(v) = b {
                    r.annotate("received-token", v);
                }
                return Ok(());
            }
            if a.is_none() {
                break;
            }
        }
        Err(bad("checker rejects identical expressions"))
    }
}
pub struct Text;
impl Expressions for Text {}

impl Report {
    fn failure(&mut self, reason: &str) {
        self.reason = reason.into();
        self.valid = false;
    }
    fn annotate(&mut self, name: &str, value: impl ToString) {
        self.witness.insert(name.into(), value.to_string());
    }
    fn import(&mut self, e: ontog_m01::Report) {
        self.failure(&e.reason);
        self.witness = e.witness;
        self.work.visits += e.work.visits;
        self.work.tokens = e.work.tokens;
        self.work.obligations = e.work.obligations;
    }
}
impl Machine {
    fn match_premises(
        &self,
        rule: &Rule,
        tail: &[Vec<String>],
        source: (usize, &[usize]),
        binding: &Binding<'_>,
        values: &mut impl Expressions,
        r: &mut Report,
    ) -> Result<()> {
        for premise in &rule.essentials {
            r.work.premises += 1;
            let mut expected = self.sequence.clone();
            let mut received = self.sequence.clone();
            expected.rows.push(vec![values.expand(
                &self.sub,
                &premise.pattern,
                binding,
                &r.bindings,
            )?]);
            received.rows.push(vec![canonical(&tail[premise.slot][0])]);
            let site = Site::Premise {
                label: &premise.label,
                consumer: source.0,
                slot: premise.slot + 1,
                producer: source.1.get(premise.slot).copied().unwrap_or_default(),
            };
            let mismatch = if let Some(equal) =
                values.compare(site, &expected.rows[0][0], &received.rows[0][0])?
            {
                !equal
            } else {
                let mut mismatch = false;
                let sets = self.sub.sets();
                sets.visit_with(
                    &self.plan.mismatch,
                    &[("expected", &expected), ("received", &received)],
                    |_| {
                        mismatch = true;
                        Ok(false)
                    },
                )?;
                r.work.visits += sets.work().visits;
                mismatch
            };
            if mismatch {
                let lhs = &expected.rows[0][0];
                let rhs = &received.rows[0][0];
                r.failure("essential-mismatch");
                r.annotate("label", &premise.label);
                r.annotate("slot", premise.slot + 1);
                values.mismatch(r, lhs, rhs)?;
                break;
            }
        }
        Ok(())
    }

    /// A step sees only a borrowed suffix. Peeking is non-destructive and
    /// commit uses the linked collection operations after every check passes.
    pub fn apply(&self, assertion: &str, context: &str, stack: &mut Stack) -> Result<Report> {
        self.apply_with(assertion, context, stack, &mut Text, 0, &[])
    }

    pub fn apply_with(
        &self,
        assertion: &str,
        context: &str,
        stack: &mut Stack,
        values: &mut impl Expressions,
        node: usize,
        origins: &[usize],
    ) -> Result<Report> {
        let rule = get(&self.rules, assertion)?;
        if !self.sub.has_context(context) {
            return Err(bad("unknown active context"));
        }
        let before = stack.0.rows.len();
        let arity = rule.labels.len();
        let mut m = self.prototype.clone();
        let mut r = Report {
            valid: false,
            output: None,
            reason: String::new(),
            witness: BTreeMap::new(),
            bindings: Table {
                keys: m.keys.clone(),
                rows: vec![],
            },
            before,
            after: before,
            work: Work::default(),
        };
        let Some(start) = before.checked_sub(arity) else {
            r.failure("stack-underflow");
            r.annotate("required", arity);
            r.annotate("available", before);
            return Ok(r);
        };
        let tail = &stack.0.rows[start..];
        let producers = origins.get(start..).unwrap_or_default();
        values.start(node, producers, &rule.parameters)?;
        // The slot number is a position in the mandatory suffix, never a
        // type-based search. Essential entries are read only when reached.
        let mut entries = self.entries.clone();
        for p in &rule.parameters.rows {
            let i: usize = p[0].parse().map_err(bad)?;
            entries.rows.push(vec![p[0].clone(), tail[i][0].clone()]);
        }
        r.work.entries = entries.rows.len();
        let sets = self.sub.sets();
        sets.visit_with(
            &self.plan.assign,
            &[("parameters", &rule.parameters), ("entries", &entries)],
            |a| {
                m.insert(a.clone())?;
                Ok(true)
            },
        )?;
        r.work.visits = sets.work().visits;
        r.bindings = (*m).clone();
        let summaries = m
            .rows
            .iter()
            .map(|a| values.evidence(&a[1], !rule.groups.is_empty()))
            .collect::<Result<Vec<_>>>()?;
        let args = m
            .rows
            .iter()
            .zip(&summaries)
            .map(|(a, v)| (a[0].as_str(), v.as_ref()))
            .collect::<Vec<_>>();
        let (binding, work) = match self.sub.bind(&rule.signature, &args)? {
            Ok(pair) => pair,
            Err(failure) => {
                r.import(failure);
                if let Some(v) = r.witness.get("formal") {
                    if let Some(row) = rule.parameters.rows.iter().find(|p| p[1] == *v) {
                        let slot: usize = row[0].parse().map_err(bad)?;
                        r.annotate("slot", slot + 1);
                        r.annotate("label", &rule.labels[slot]);
                        r.annotate("received", &tail[slot][0]);
                    }
                }
                return Ok(r);
            }
        };
        r.work.visits += work.visits;
        r.work.tokens = work.tokens;
        for distinct in [self.plan.distinct_first, !self.plan.distinct_first] {
            if distinct {
                let mut w = BindingWork::default();
                if let Some(err) =
                    self.sub
                        .check_distinct(&binding, context, &rule.groups, &mut w)?
                {
                    r.failure(&err.reason);
                    r.witness = err.witness;
                }
                r.work.obligations = w.obligations;
                r.work.visits += w.visits;
            } else {
                self.match_premises(rule, tail, (node, producers), &binding, values, &mut r)?;
            }
            if !r.reason.is_empty() {
                return Ok(r);
            }
        }
        let result = values.expand(&self.sub, &rule.conclusion, &binding, &r.bindings)?;
        // All stacks are private instances of a checked one-column
        // push/top/pop prototype. No failing user checks after this point.
        for _ in 0..arity {
            stack.0.remove(&[]).expect("linked stack pop");
        }
        stack.push(&result)?;
        r.work.conclusions = 1;
        r.after = stack.0.rows.len();
        r.output = Some(result);
        r.reason = "ok".into();
        r.valid = true;
        Ok(r)
    }
}

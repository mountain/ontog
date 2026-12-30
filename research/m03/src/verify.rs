use super::*;

/// A step position belongs to a particular proof, including during descent.
#[derive(Clone, Copy)]
pub struct Position<'a> {
    pub goal: &'a str,
    pub script: &'a [String],
    pub step: usize,
    pub block: usize,
    pub top: Option<usize>,
    pub height: usize,
    pub next_node: usize,
}

pub enum Instruction<'a> {
    Label(&'a str),
    Recall { slot: usize, producer: usize },
    End,
    Reject(&'static str),
}

/// Only trusted readers implement this interface. State is fresh per proof.
pub trait Instructions {
    type State: Default;
    fn next<'a>(
        &mut self,
        machine: &'a Machine,
        position: Position<'a>,
        state: &mut Self::State,
    ) -> Result<Instruction<'a>>;
}
struct Labels;
impl Instructions for Labels {
    type State = ();
    fn next<'a>(&mut self, _: &'a Machine, p: Position<'a>, _: &mut ()) -> Result<Instruction<'a>> {
        Ok(p.script
            .get(p.step - 1)
            .map_or(Instruction::End, |s| Instruction::Label(s)))
    }
}

struct Frame<'a, S> {
    goal: &'a str,
    declaration: &'a Label,
    script: &'a [String],
    pc: usize,
    stack: Stack,
    origins: Vec<usize>,
    waiting: Option<&'a str>,
    state: S,
}
impl Report {
    fn new() -> Result<Self> {
        Ok(Self {
            valid: true,
            reason: "ok".into(),
            entered: vec![],
            work: Work::default(),
            failure: BTreeMap::new(),
            references: table(include_str!(
                "../packages/source/data/reference-log.relation"
            ))?,
            nodes: table(include_str!("../packages/source/data/proof-nodes.relation"))?,
            dependencies: table(include_str!(
                "../packages/source/data/dependency-edges.relation"
            ))?,
            completed: table("{name:theorem}｜{integer:root}")?,
        })
    }
    fn reject<S>(mut self, f: &Frame<S>, why: &str, reference: Option<&str>) -> Self {
        self.valid = false;
        self.reason = why.into();
        self.failure.insert("theorem".into(), f.goal.into());
        self.failure.insert("step".into(), (f.pc + 1).to_string());
        if let Some(s) = reference {
            self.failure.insert("reference".into(), s.into());
        }
        self.failure
            .insert("height".into(), f.origins.len().to_string());
        self
    }
}

impl Machine {
    fn start<'a, S: Default>(
        &'a self,
        goal: &'a str,
        script: Option<&'a [String]>,
        report: &mut Report,
    ) -> Result<Frame<'a, S>> {
        let d = self
            .labels
            .get(goal)
            .ok_or_else(|| bad("unknown-theorem"))?;
        if self.source.rows[d.at - 1][0] != "$p" {
            return Err(bad("not-a-theorem"));
        }
        report.entered.push(goal.into());
        report.work.proofs += 1;
        Ok(Frame {
            goal,
            declaration: d,
            script: script.unwrap_or(&d.script),
            pc: 0,
            stack: self.app.stack()?,
            origins: vec![],
            waiting: None,
            state: S::default(),
        })
    }

    // Index one requested declaration. Emit only the applicable order/extent
    // witnesses for this request. The L1 joins decide whether to expose it.
    pub fn resolution(&self, goal: &str, step: usize, reference: &str) -> Result<Vec<String>> {
        let declaration = self
            .labels
            .get(goal)
            .ok_or_else(|| bad("unknown-theorem"))?;
        let at = declaration.at;
        let mut record = row([
            goal,
            &at.to_string(),
            &declaration.block.to_string(),
            &step.to_string(),
            reference,
            "-",
            "-",
            "-",
            "unknown-label",
        ]);
        if let Some(d) = self.labels.get(reference) {
            let kind = self.source.rows[d.at - 1][0].as_str();
            let owner = d.block.to_string();
            record[5] = kind.into();
            record[6] = d.at.to_string();
            record[7] = owner.clone();
            let mut c = self.plan.candidate.clone();
            c.rows.push(row([reference, kind, &owner]));
            let mut prior = self.plan.preceding.clone();
            if d.at < at {
                prior.rows.push(row([reference]))
            }
            let mut extent = self.plan.extent.clone();
            extent.rows.push(row([&owner, "database"]));
            let b = &self.blocks[d.block];
            if b.open < at && at < b.end {
                extent.rows.push(row([&owner, "block"]))
            }
            let visible = self.app.substitution().sets().evaluate(
                &self.plan.resolve,
                &[
                    ("candidate", &c),
                    ("preceding", &prior),
                    ("extent", &extent),
                ],
            )?;
            record[8] = match visible.rows.as_slice() {
                [] if d.at == at => "self-reference".into(),
                [] if d.at > at => "forward-reference".into(),
                [] if matches!(kind, "$f" | "$e") => "inactive-hypothesis".into(),
                [] => "hidden-assertion".into(),
                [r] if r[..3] == c.rows[0]
                    && d.at < at
                    && extent.rows.iter().any(|v| v[1] == r[3])
                    && matches!(
                        (kind, r[3].as_str(), r[4].as_str()),
                        ("$f" | "$e", "block", "push") | ("$a", _, "apply") | ("$p", _, "verify")
                    ) =>
                {
                    r[4].clone()
                }
                _ => return Err(bad("unsafe or ambiguous visibility rule")),
            };
        }
        Ok(record)
    }

    // A pending caller resumes the same step after a dependency has succeeded.
    // Only completed, single-result proofs enter the request-local memo.
    pub(super) fn run<'a>(
        &'a self,
        targets: &[&'a str],
        script: Option<&'a [String]>,
    ) -> Result<Report> {
        self.execute(targets, script, &mut Labels, &mut ontog_m02::Text)
    }
    pub(super) fn execute<'a, I: Instructions>(
        &'a self,
        targets: &[&'a str],
        script: Option<&'a [String]>,
        reader: &mut I,
        values: &mut impl ontog_m02::Expressions,
    ) -> Result<Report> {
        let mut report = Report::new()?;
        let mut done = BTreeMap::new();
        let mut frames: Vec<Frame<'a, I::State>> = vec![];
        for &target in targets {
            if done.contains_key(target) {
                continue;
            }
            frames.push(self.start(target, script, &mut report)?);
            while let Some(f) = frames.last_mut() {
                let node = report.nodes.rows.len() + 1;
                let position = Position {
                    goal: f.goal,
                    script: f.script,
                    step: f.pc + 1,
                    block: f.declaration.block,
                    top: f.origins.last().copied(),
                    height: f.origins.len(),
                    next_node: node,
                };
                let instruction = if let Some(reference) = f.waiting {
                    Instruction::Label(reference)
                } else {
                    reader.next(self, position, &mut f.state)?
                };
                let reference = match instruction {
                    Instruction::Label(label) => label,
                    Instruction::Reject(why) => return Ok(report.reject(f, why, None)),
                    Instruction::Recall { slot, producer } => {
                        let Some(saved) = producer
                            .checked_sub(1)
                            .and_then(|n| report.nodes.rows.get(n))
                        else {
                            return Err(bad("missing producer"));
                        };
                        if saved[1] != f.goal {
                            return Err(bad("non-local producer"));
                        }
                        let label = format!("@{slot}");
                        let step = position.step.to_string();
                        let block = position.block.to_string();
                        f.stack.push(&saved[4])?;
                        f.origins.push(node);
                        report.work.steps += 1;
                        report.references.rows.push(row([
                            f.goal,
                            &f.declaration.at.to_string(),
                            &block,
                            &step,
                            &label,
                            "saved",
                            "-",
                            &block,
                            "recall",
                        ]));
                        report.dependencies.rows.push(row([
                            &node.to_string(),
                            "reuse",
                            &label,
                            &producer.to_string(),
                        ]));
                        report.nodes.rows.push(row([
                            &node.to_string(),
                            f.goal,
                            &step,
                            &label,
                            f.stack.top().unwrap(),
                        ]));
                        f.pc += 1;
                        continue;
                    }
                    Instruction::End => {
                        if f.origins.len() != 1 {
                            return Ok(report.reject(f, "stack-size", None));
                        }
                        let expected =
                            values.literal(&self.source.rows[f.declaration.at - 1][2])?;
                        let derived = f
                            .stack
                            .top()
                            .ok_or_else(|| bad("missing final expression"))?;
                        let site = ontog_m02::Site::Claim {
                            label: f.goal,
                            producer: f.origins[0],
                        };
                        if !values
                            .compare(site, &expected, derived)?
                            .unwrap_or(expected == derived)
                        {
                            report.failure.insert("expected".into(), expected.clone());
                            report
                                .failure
                                .insert("derived".into(), f.stack.top().unwrap().into());
                            return Ok(report.reject(f, "claim-mismatch", None));
                        }
                        done.insert(f.goal, f.origins[0]);
                        report
                            .completed
                            .rows
                            .push(row([f.goal, &f.origins[0].to_string()]));
                        frames.pop();
                        continue;
                    }
                };
                let op = if f.waiting.is_some() {
                    "verify".into()
                } else {
                    report.work.steps += 1;
                    let record = self.resolution(f.goal, position.step, reference)?;
                    let op = record[8].clone();
                    report.references.rows.push(record);
                    op
                };
                match op.as_str() {
                    "push" => {
                        let d = &self.labels[reference];
                        f.stack
                            .push(&values.literal(&self.source.rows[d.at - 1][2])?)?;
                    }
                    "apply" | "verify" => {
                        let mut proof = None;
                        if op == "verify" {
                            if let Some(&root) = done.get(reference) {
                                if f.waiting.is_none() {
                                    report.work.hits += 1
                                }
                                proof = Some(root);
                            } else {
                                f.waiting = Some(reference);
                                frames.push(self.start(reference, None, &mut report)?);
                                continue;
                            }
                        }
                        let result = self.app.apply_with(
                            reference,
                            f.goal,
                            &mut f.stack,
                            values,
                            node,
                            &f.origins,
                        )?;
                        if !result.valid {
                            report.failure = result.witness;
                            return Ok(report.reject(f, &result.reason, Some(reference)));
                        }
                        let formal = self.app.mandatory(reference)?;
                        let first = f.origins.len() - formal.len();
                        for (label, id) in formal.iter().zip(f.origins.drain(first..)) {
                            report.dependencies.rows.push(row([
                                &node.to_string(),
                                "argument",
                                label,
                                &id.to_string(),
                            ]));
                        }
                        if let Some(root) = proof {
                            report.dependencies.rows.push(row([
                                &node.to_string(),
                                "proof",
                                reference,
                                &root.to_string(),
                            ]));
                        }
                    }
                    _ => return Ok(report.reject(f, &op, Some(reference))),
                }
                f.origins.push(node);
                debug_assert_eq!(f.origins.len(), f.stack.table().rows.len());
                report.nodes.rows.push(row([
                    &node.to_string(),
                    f.goal,
                    &(f.pc + 1).to_string(),
                    reference,
                    f.stack.top().unwrap(),
                ]));
                f.pc += 1;
                f.waiting = None;
            }
        }
        Ok(report)
    }
}

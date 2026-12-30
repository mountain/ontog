use super::*;

struct Frame<'a> {
    goal: &'a str,
    declaration: &'a Label,
    script: &'a [String],
    pc: usize,
    stack: Stack,
    origins: Vec<usize>,
    waiting: bool,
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
    fn reject(mut self, f: &Frame, why: &str) -> Self {
        self.valid = false;
        self.reason = why.into();
        self.failure.insert("theorem".into(), f.goal.into());
        self.failure.insert("step".into(), (f.pc + 1).to_string());
        if let Some(s) = f.script.get(f.pc) {
            self.failure.insert("reference".into(), s.clone());
        }
        self.failure
            .insert("height".into(), f.origins.len().to_string());
        self
    }
}

impl Machine {
    fn start<'a>(
        &'a self,
        goal: &'a str,
        script: Option<&'a [String]>,
        report: &mut Report,
    ) -> Result<Frame<'a>> {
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
            waiting: false,
        })
    }

    // Index one requested declaration. Emit only the applicable order/extent
    // witnesses for this request. The L1 joins decide whether to expose it.
    fn resolve(&self, f: &Frame, reference: &str, report: &mut Report) -> Result<String> {
        let at = f.declaration.at;
        let mut record = row([
            f.goal,
            &at.to_string(),
            &f.declaration.block.to_string(),
            &(f.pc + 1).to_string(),
            reference,
            "-",
            "-",
            "-",
            "unknown-label",
        ]);
        report.work.steps += 1;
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
        let outcome = record[8].clone();
        report.references.rows.push(record);
        Ok(outcome)
    }

    // A pending caller resumes the same step after a dependency has succeeded.
    // Only completed, single-result proofs enter the request-local memo.
    pub(super) fn run<'a>(
        &'a self,
        targets: &[&'a str],
        script: Option<&'a [String]>,
    ) -> Result<Report> {
        let mut report = Report::new()?;
        let mut done = BTreeMap::new();
        let mut frames = vec![];
        for &target in targets {
            if done.contains_key(target) {
                continue;
            }
            frames.push(self.start(target, script, &mut report)?);
            while let Some(f) = frames.last_mut() {
                let Some(reference) = f.script.get(f.pc) else {
                    if f.origins.len() != 1 {
                        return Ok(report.reject(f, "stack-size"));
                    }
                    let expected = &self.source.rows[f.declaration.at - 1][2];
                    if f.stack.top() != Some(expected.as_str()) {
                        report.failure.insert("expected".into(), expected.clone());
                        report
                            .failure
                            .insert("derived".into(), f.stack.top().unwrap().into());
                        return Ok(report.reject(f, "claim-mismatch"));
                    }
                    done.insert(f.goal, f.origins[0]);
                    report
                        .completed
                        .rows
                        .push(row([f.goal, &f.origins[0].to_string()]));
                    frames.pop();
                    continue;
                };
                let op = if f.waiting {
                    "verify".into()
                } else {
                    self.resolve(f, reference, &mut report)?
                };
                let node = report.nodes.rows.len() + 1;
                match op.as_str() {
                    "push" => {
                        let d = &self.labels[reference];
                        f.stack.push(&self.source.rows[d.at - 1][2])?;
                    }
                    "apply" | "verify" => {
                        let mut proof = None;
                        if op == "verify" {
                            if let Some(&root) = done.get(reference.as_str()) {
                                if !f.waiting {
                                    report.work.hits += 1
                                }
                                proof = Some(root);
                            } else {
                                f.waiting = true;
                                frames.push(self.start(reference, None, &mut report)?);
                                continue;
                            }
                        }
                        let result = self.app.apply(reference, f.goal, &mut f.stack)?;
                        if !result.valid {
                            report.failure = result.witness;
                            return Ok(report.reject(f, &result.reason));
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
                    _ => return Ok(report.reject(f, &op)),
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
                f.waiting = false;
            }
        }
        Ok(report)
    }
}

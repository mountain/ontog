use super::*;
impl Machine {
    fn counterexample(
        &self,
        phase: &str,
        tables: &[(&str, &Table)],
        work: &mut Work,
    ) -> Result<Option<Report>> {
        for check in self.checks.iter().filter(|r| r[0] == phase) {
            let mut witness = None;
            let keys = self.sets.visit_with(&check[1], tables, |r| {
                witness = Some(r.clone());
                Ok(false)
            })?;
            work.visits += self.sets.work().visits;
            if let Some(row) = witness {
                return Ok(Some(Report {
                    valid: false,
                    output: None,
                    reason: check[2].clone(),
                    witness: keys.into_iter().map(|(_, name)| name).zip(row).collect(),
                    work: *work,
                }));
            }
        }
        Ok(None)
    }

    /// Bind the typecode separately. Never interpret the body as a template.
    pub fn apply(&self, pattern: &str, context: &str, args: &[(&str, &str)]) -> Result<Report> {
        let p = lookup(&self.patterns, pattern)?;
        let groups = lookup(&self.contexts, context)?;
        let mut work = Work::default();
        let new = |n: &str| self.inputs[n].clone();
        let (mut given, mut other, mut identity) = (new("given"), new("other"), new("identity"));
        let mut values = BTreeMap::new();
        for (i, &(key, expr)) in args.iter().enumerate() {
            let s = expr.trim_start_matches(|c: char| c.is_ascii_whitespace());
            let k = s.find(|c: char| c.is_ascii_whitespace()).unwrap_or(s.len());
            let (head, body) = s.split_at(k);
            values.insert(
                key,
                body.trim_start_matches(|c: char| c.is_ascii_whitespace()),
            );
            given
                .rows
                .push(vec![key.into(), head.into(), i.to_string()]);
            other.rows.push(vec![key.into(), i.to_string()]);
            identity.rows.push(vec![i.to_string(), i.to_string()]);
        }
        if let Some(r) = self.counterexample(
            "binding",
            &[
                ("slots", &p.slots),
                ("given", &given),
                ("other", &other),
                ("identity", &identity),
            ],
            &mut work,
        )? {
            return Ok(r);
        }
        let mut tokens = new("tokens");
        for &(v, _) in args {
            for (i, t) in values[v].split_ascii_whitespace().enumerate() {
                tokens
                    .rows
                    .push(vec![v.into(), (i + 1).to_string(), t.into()]);
            }
        }
        work.tokens = tokens.rows.len();
        if let Some(r) = self.counterexample(
            "sequence",
            &[("tokens", &tokens), ("alphabet", &self.inputs["alphabet"])],
            &mut work,
        )? {
            return Ok(r);
        }
        if !p.groups.is_empty() {
            let uses = self.sets.evaluate(
                &self.occurrences,
                &[
                    ("tokens", &tokens),
                    ("variables", &self.inputs["variables"]),
                ],
            )?;
            work.visits += self.sets.work().visits;
            let (mut lg, mut rg) = (new("left-group"), new("right-group"));
            for (i, group) in groups.iter().enumerate() {
                for v in group {
                    lg.rows.push(vec![i.to_string(), v.clone()]);
                    rg.rows.push(vec![i.to_string(), v.clone()]);
                }
            }
            // Produce one formal pair at a time. Only L1 joins the two
            // occurrence sets; it can stop before visiting the entire product.
            for group in &p.groups {
                for (i, x) in group.iter().enumerate() {
                    for y in &group[i + 1..] {
                        work.obligations += 1;
                        let side = |name: &str, v: &str| {
                            let mut t = new(name);
                            for r in &uses.rows {
                                if r[0] == v {
                                    t.rows
                                        .push(vec![work.obligations.to_string(), r[1].clone()]);
                                }
                            }
                            t
                        };
                        let a = side("left-use", x);
                        let b = side("right-use", y);
                        if let Some(mut r) = self.counterexample(
                            "distinct",
                            &[
                                ("left-use", &a),
                                ("right-use", &b),
                                ("left-group", &lg),
                                ("right-group", &rg),
                                ("diagonal", &self.inputs["diagonal"]),
                            ],
                            &mut work,
                        )? {
                            r.witness.insert("first-formal".into(), x.clone());
                            r.witness.insert("second-formal".into(), y.clone());
                            return Ok(r);
                        }
                    }
                }
            }
        }
        let output = p.fill(&values)?;
        work.fills = p.slots.rows.len();
        Ok(Report {
            valid: true,
            reason: "ok".into(),
            output: Some(output),
            witness: BTreeMap::new(),
            work,
        })
    }
}

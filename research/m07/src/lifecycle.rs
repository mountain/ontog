//! Evaluate the ordinary lifetime relations at the commit boundary. The
//! verifier owns the assertion and validates the complete resource partition.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
const PARTS: [&str; 6] = [
    "assertion",
    "proof-source",
    "dependencies",
    "proof-graph",
    "stack",
    "saved-steps",
];
pub(super) struct Lifetime {
    retain: String,
    release: String,
    restore: String,
    closing: Table,
    ordinary: Option<(BTreeSet<String>, Disposition)>,
}
#[derive(Debug, Clone, Copy)]
pub struct Disposition {
    pub dependencies: bool,
    pub graph: bool,
}
impl Lifetime {
    pub fn load(sets: &Sets, ns: &str) -> Result<Self> {
        let cat = &sets.bundle().catalog;
        let cfg = cat.get(cat.resolve(ns, "lifecycle")?)?;
        if cfg.kind != "schemeta" {
            return Err(bad("expected lifecycle.schemeta"));
        }
        let name = |r: &str| cfg.data.one(&[], r).map(str::to_owned);
        let mut plan = Self {
            ordinary: None,
            retain: name("retain")?,
            release: name("release")?,
            restore: name("restore")?,
            closing: table(include_str!("../packages/lifecycle/data/closing.relation"))?,
        };
        for root in [plan.retain.as_str(), plan.release.as_str(), "pinned"] {
            if sets.visit_with(root, &[], |_| Ok(false))?
                != table("{name:theorem}｜{state:part}｜{lifetime:until}")?.keys
            {
                return Err(bad("unexpected lifetime schema"));
            }
        }
        if sets.visit_with(&plan.restore, &[], |_| Ok(false))?
            != table("{name:theorem}｜{integer:ordinal}｜{integer:begin}｜{integer:end}")?.keys
        {
            return Err(bad("unexpected origin schema"));
        }
        // Preserve the original bootstrap check, including its errors.
        let default = plan.evaluate(sets, "")?;
        if let Ok(names) = plan.support(sets, ns) {
            if !names.contains("") {
                plan.ordinary = Some((names, default));
            }
        }
        Ok(plan)
    }

    /// L1 links plans by name. Projection preserves roles, matches compare
    /// equal roles only, and duplicate elimination tests tuple equality.
    /// Hence a permutation of theorem names fixing every reachable constant
    /// commutes with all these operations. Other operations opt out.
    fn support(&self, sets: &Sets, ns: &str) -> Result<BTreeSet<String>> {
        let cat = &sets.bundle().catalog;
        let get = |name: &str| Ok::<_, Error>(&cat.get(cat.resolve(ns, name)?)?.data);
        let spec = get("sets")?;
        let readings = get(spec.one(&[], "readings")?)?;
        let mut rules = BTreeMap::new();
        for plan in get(spec.one(&[], "plans")?)?.column("plan")? {
            for row in &get(plan)?.rows {
                rules.insert(row[0].as_str(), row);
            }
        }
        let mut names = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let mut todo = vec![self.retain.as_str(), self.release.as_str(), "pinned"];
        while let Some(name) = todo.pop() {
            if !visited.insert(name) {
                continue;
            }
            if let Some(row) = rules.get(name) {
                todo.push(&row[2]);
                match readings.one(&[("reading", &row[1])], "operation")? {
                    "project" => {}
                    "join" | "exists" | "absent" => todo.push(&row[3]),
                    _ => return Err(bad("not an equality-only lifetime plan")),
                }
            } else {
                let facts = get(name)?;
                if let Some(i) = facts.keys.iter().position(|(_, role)| role == "theorem") {
                    names.extend(facts.rows.iter().map(|r| r[i].clone()));
                }
            }
        }
        Ok(names)
    }

    pub fn decide(&self, sets: &Sets, name: &str) -> Result<Disposition> {
        if let Some((names, default)) = &self.ordinary {
            if !names.contains(name) {
                return Ok(*default);
            }
        }
        self.evaluate(sets, name)
    }

    fn evaluate(&self, sets: &Sets, name: &str) -> Result<Disposition> {
        let mut closing = self.closing.clone();
        closing.rows = PARTS
            .iter()
            .map(|p| vec![name.into(), (*p).into()])
            .collect();
        let inputs = [("closing", &closing)];
        let mut keep = [None; 6];
        for (plan, retain, pin) in [
            (self.retain.as_str(), true, false),
            (self.release.as_str(), false, false),
            ("pinned", true, true),
        ] {
            sets.visit_with(plan, &inputs, |r| {
                let i = PARTS
                    .iter()
                    .position(|&s| s == r[1])
                    .ok_or_else(|| bad("unexpected state"))?;
                if r[0] != name
                    || r[2]
                        != if retain && !pin {
                            "database"
                        } else {
                            "theorem"
                        }
                    || (pin && r[1] != "proof-graph")
                    || keep[i].replace(retain).is_some()
                {
                    return Err(bad("ambiguous lifetime"));
                }
                Ok(true)
            })?;
        }
        let [Some(true), Some(true), Some(dependencies), Some(graph), Some(false), Some(false)] =
            keep
        else {
            return Err(bad("unsafe or incomplete lifetime partition"));
        };
        Ok(Disposition {
            dependencies,
            graph,
        })
    }
    pub fn origin(
        &self,
        sets: &Sets,
        name: &str,
        ordinal: usize,
        span: (usize, usize),
    ) -> Result<Table> {
        let mut requests = table(include_str!(
            "../packages/lifecycle/data/requests-for-proof.relation"
        ))?;
        let mut established = table(include_str!(
            "../packages/lifecycle/data/established.relation"
        ))?;
        let mut sources = table(include_str!(
            "../packages/lifecycle/data/proof-sources.relation"
        ))?;
        requests.rows.push(vec![name.into()]);
        established
            .rows
            .push(vec![name.into(), ordinal.to_string()]);
        sources
            .rows
            .push(vec![name.into(), span.0.to_string(), span.1.to_string()]);
        let row = sets.evaluate(
            &self.restore,
            &[
                ("requests-for-proof", &requests),
                ("established", &established),
                ("proof-sources", &sources),
            ],
        )?;
        if row.rows
            != [vec![
                name.to_owned(),
                ordinal.to_string(),
                span.0.to_string(),
                span.1.to_string(),
            ]]
        {
            return Err(bad("source does not belong to this theorem"));
        }
        Ok(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ontog_wd1::Bundle;

    fn field<'a>(b: &'a mut Bundle, name: &str) -> &'a mut Table {
        let file = b.catalog.resolve("examples", name).unwrap().to_owned();
        &mut b.catalog.files.get_mut(&file).unwrap().data
    }

    #[test]
    fn finite_support_preserves_exceptions_and_uses_only_reachable_facts() -> Result<()> {
        let mut b = Bundle::load("target/deployment")?;
        field(&mut b, "landmarks").rows = vec![vec!["alpha".into()]];
        // Literal columns with the same role in the unrelated origin query
        // must not grow the support of the three commit queries.
        field(&mut b, "requests-for-proof").rows = vec![vec!["irrelevant".into()]];
        let sets = Sets::from_bundle(b, "examples")?;
        let policy = Lifetime::load(&sets, "examples")?;
        let (names, _) = policy.ordinary.as_ref().unwrap();
        assert_eq!(*names, BTreeSet::from(["alpha".to_owned()]));
        for label in ["alpha", "another", "irrelevant", "proof-graph", "database"] {
            let expected = policy.evaluate(&sets, label)?;
            let got = policy.decide(&sets, label)?;
            assert_eq!(got.graph, label == "alpha");
            assert_eq!(
                (got.graph, got.dependencies),
                (expected.graph, expected.dependencies)
            );
        }
        Ok(())
    }

    #[test]
    fn a_duplicate_exception_still_fails_when_that_theorem_is_reached() -> Result<()> {
        let mut b = Bundle::load("target/deployment")?;
        field(&mut b, "landmarks").rows = vec![vec!["bad".into()]; 2];
        let sets = Sets::from_bundle(b, "examples")?;
        let policy = Lifetime::load(&sets, "examples")?;
        assert!(!policy.decide(&sets, "ordinary")?.graph);
        let err = policy.decide(&sets, "bad").unwrap_err();
        assert!(err.to_string().contains("ambiguous lifetime"));
        Ok(())
    }

    #[test]
    fn a_reachable_range_keeps_the_original_interpreter() -> Result<()> {
        let mut b = Bundle::load("target/deployment")?;
        *field(&mut b, "landmarks") =
            table("{integer:lower}｜{integer:upper}｜{name:theorem}\n\n1\n1\nspecial\n")?;
        let plan = field(&mut b, "lifecycle-plan");
        plan.rows.iter_mut().find(|r| r[0] == "pinned").unwrap()[3] = "exception".into();
        for row in [
            ["candidates", "range", "landmarks", "{integer:ordinal}"],
            ["exception", "project", "candidates", "{name:theorem}"],
        ] {
            plan.rows.push(row.map(str::to_owned).to_vec());
        }
        let sets = Sets::from_bundle(b, "examples")?;
        let policy = Lifetime::load(&sets, "examples")?;
        assert!(policy.ordinary.is_none());
        assert!(!policy.decide(&sets, "other")?.graph);
        assert!(policy.decide(&sets, "special")?.graph);
        Ok(())
    }

    #[test]
    fn distinct_project_and_intersect_preserve_default_and_named_decisions() -> Result<()> {
        let mut b = Bundle::load("target/deployment")?;
        field(&mut b, "landmarks").rows = vec![vec!["named".into()]; 2];
        let plan = field(&mut b, "lifecycle-plan");
        plan.rows.iter_mut().find(|r| r[0] == "pinned").unwrap()[3] = "eligible".into();
        for row in [
            ["unique", "distinct", "landmarks", "{name:theorem}"],
            ["eligible", "intersect", "unique", "landmarks"],
        ] {
            plan.rows.push(row.map(str::to_owned).to_vec());
        }
        let sets = Sets::from_bundle(b, "examples")?;
        let plan = Lifetime::load(&sets, "examples")?;
        assert_eq!(
            plan.ordinary.as_ref().unwrap().0,
            BTreeSet::from(["named".to_owned()])
        );
        assert!(plan.decide(&sets, "named")?.graph);
        assert!(!plan.decide(&sets, "other")?.graph);
        Ok(())
    }

    #[test]
    fn budget_failure_is_never_cached_as_a_success() -> Result<()> {
        let mut sets = Sets::load("target/deployment", "examples")?;
        sets.budget = 1;
        match Lifetime::load(&sets, "examples") {
            Err(e) => assert!(e.to_string().contains("work budget exceeded")),
            Ok(_) => panic!("accepted an insufficient budget"),
        }
        Ok(())
    }

    /// Optional ablation on the same already-loaded L1 plan. No proof work
    /// or input parsing is included in these times.
    #[test]
    #[ignore = "requires an M07_LABELS reference TSV"]
    fn policy_cost() -> Result<()> {
        use std::{fmt::Write, hint::black_box, time::Instant};
        let directory =
            std::path::PathBuf::from(std::env::var_os("M07_OUTPUT").expect("set M07_OUTPUT"));
        let rows =
            std::fs::read_to_string(std::env::var_os("M07_LABELS").expect("set M07_LABELS"))?;
        let labels: Vec<_> = rows
            .lines()
            .map(|r| r.split_once('\t').unwrap().0)
            .collect();
        assert_eq!(labels.len(), 48_699);
        let sets = Sets::load("target/deployment", "examples")?;
        let plan = Lifetime::load(&sets, "examples")?;
        let (exceptions, _) = plan.ordinary.as_ref().expect("equality plan required");
        assert!(exceptions.is_empty());
        let mut data = vec![];
        for round in 0..3 {
            for compiled in [round % 2 != 0, round % 2 == 0] {
                let mut decisions = Vec::with_capacity(labels.len());
                let start = Instant::now();
                for &label in &labels {
                    let decision = if compiled {
                        black_box(&plan).decide(&sets, black_box(label))?
                    } else {
                        black_box(&plan).evaluate(&sets, black_box(label))?
                    };
                    decisions.push(black_box((decision.dependencies, decision.graph)));
                }
                let time_ns = start.elapsed().as_nanos();
                assert!(decisions.iter().all(|d| *d == (true, false)));
                let mut output = String::new();
                for (label, (deps, graph)) in labels.iter().zip(&decisions) {
                    writeln!(output, "{label}\t{}\t{}", u8::from(*deps), u8::from(*graph)).unwrap();
                }
                std::fs::write(directory.join(format!("{round}-{compiled}.tsv")), output)?;
                data.push(serde_json::json!({"round":round,"compiled":compiled,"total_ns":time_ns,"labels":labels.len()}));
            }
        }
        println!("M07 policy {}", serde_json::to_string(&data).unwrap());
        Ok(())
    }
}

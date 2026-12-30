//! Evaluate the ordinary lifetime relations at the commit boundary. The
//! verifier owns the assertion and validates the complete resource partition.
use super::*;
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
        let plan = Self {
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
        plan.decide(sets, "")?;
        Ok(plan)
    }
    pub fn decide(&self, sets: &Sets, name: &str) -> Result<Disposition> {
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

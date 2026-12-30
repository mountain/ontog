//! Only a small indexed candidate set reaches each WD1 query. Policy
//! selects an action or cut. It cannot declare two arbitrary spans equal.
use super::*;
pub(super) struct Plan {
    compare: String,
    align: String,
    reuse: String,
    pub explain: String,
    encounter: Table,
    boundaries: Table,
    goal: Table,
    pub proofs: Table,
    pub uses: Table,
    pub demands: Table,
}
impl Plan {
    pub fn load(sets: &Sets, ns: &str) -> Result<Self> {
        let b = sets.bundle();
        let get = |key: &str, kind: &str| {
            let d = b.catalog.get(b.catalog.resolve(ns, key)?)?;
            if d.kind != kind {
                return Err(bad(format!("unexpected kind for {key}")));
            }
            Ok(&d.data)
        };
        let cfg = get("interval", "schemeta")?;
        let name = |key| cfg.one(&[], key).map(str::to_owned);
        let input = |key: &str, header: &str| {
            let t = get(key, "relation")?;
            if !t.rows.is_empty() || t.keys != table(header)?.keys {
                return Err(bad(format!("invalid empty input {key}")));
            }
            Ok(t.clone())
        };
        macro_rules! relation {
            ($key:literal) => {
                input(
                    $key,
                    include_str!(concat!("../packages/interval/data/", $key, ".relation")),
                )?
            };
        }
        let p = Self {
            compare: name("compare")?,
            align: name("align")?,
            reuse: name("reuse")?,
            explain: name("explain")?,
            encounter: relation!("encounter"),
            boundaries: relation!("boundaries"),
            goal: relation!("interval-goal"),
            proofs: relation!("interval-equalities"),
            uses: relation!("interval-uses"),
            demands: relation!("demands"),
        };
        for (root, keys) in [
            (&p.compare, table("{shape:shape}｜{operation:action}")?.keys),
            (&p.align, p.boundaries.keys.clone()),
            (&p.reuse, p.proofs.keys.clone()),
        ] {
            if sets.visit_with(root, &[], |_| Ok(false))? != keys {
                return Err(bad("unexpected interval plan schema"));
            }
        }
        sets.visit_with(&p.explain, &[], |_| Ok(false))?;
        Ok(p)
    }
    pub fn action(&self, sets: &Sets, kind: &str) -> Result<String> {
        let mut encounter = self.encounter.clone();
        encounter.rows.push(vec![kind.into()]);
        let output = sets.evaluate(&self.compare, &[("encounter", &encounter)])?;
        match output.rows.as_slice() {
            [row] if row[0] == kind => Ok(row[1].clone()),
            _ => Err(bad("missing or ambiguous comparison action")),
        }
    }
    pub fn cut(&self, sets: &Sets, l: usize, r: usize) -> Result<usize> {
        let mut options = self.boundaries.clone();
        options.rows.push(vec!["left".into(), l.to_string()]);
        options.rows.push(vec!["right".into(), r.to_string()]);
        let result = sets.evaluate(&self.align, &[("boundaries", &options)])?;
        match result.rows.as_slice() {
            [row] if row == &options.rows[0] => Ok(l),
            [row] if row == &options.rows[1] => Ok(r),
            _ => Err(bad("missing or ambiguous interval boundary")),
        }
    }
    /// Ask for the actual demand in both orientations. Supply at most one
    /// proven candidate from the symmetric index.
    pub fn reuse(&self, sets: &Sets, mut spans: [String; 5], row: &[String]) -> Result<bool> {
        let mut goal = self.goal.clone();
        if spans[..2] != spans[2..4] {
            goal.rows.push(spans.to_vec());
            spans.swap(0, 2);
            spans.swap(1, 3);
        }
        goal.rows.push(spans.into());
        let mut fact = self.proofs.clone();
        fact.rows.push(row.to_vec());
        let matches = sets.evaluate(
            &self.reuse,
            &[("interval-goal", &goal), ("interval-equalities", &fact)],
        )?;
        match matches.rows.as_slice() {
            [] => Ok(false),
            [r] if r == row => Ok(true),
            _ => Err(bad("invalid interval evidence")),
        }
    }
}

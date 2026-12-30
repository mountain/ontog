//! Supply only the indexed row, never scan the proof's whole save table.
use super::*;
pub(super) struct Plan {
    save: String,
    read: String,
    pub explain: String,
    pub proposal: usize,
    save_point: Table,
    top: Table,
    read_point: Table,
    pub saved: Table,
    pub reads: Table,
}
fn one(mut t: Table, values: Vec<String>) -> Table {
    t.rows.push(values);
    t
}
fn fields<const N: usize>(values: [&str; N]) -> Vec<String> {
    values.map(str::to_owned).into()
}
fn single(t: &Table) -> Result<&[String]> {
    match t.rows.as_slice() {
        [r] => Ok(r),
        [] => Err(bad("sharing rule has no result")),
        _ => Err(bad("ambiguous sharing rule")),
    }
}
impl Plan {
    pub fn load(base: &Base, ns: &str) -> Result<Self> {
        let sets = base.applications().substitution().sets();
        let b = sets.bundle();
        let cfg = data(b, ns, "sharing", "schemeta")?;
        let name = |k| cfg.one(&[], k).map(str::to_owned);
        let input = |key, h| -> Result<Table> {
            let t = data(b, ns, key, "relation")?;
            if !t.rows.is_empty() || t.keys != Table::parse("header.relation", h)?.keys {
                return Err(bad(format!("invalid empty input {key}")));
            }
            Ok(t.clone())
        };
        let visibility = data(b, ns, "visibility", "schemeta")?;
        let proposal = b
            .engine()?
            .id(b.catalog.resolve(ns, visibility.one(&[], "proposal")?)?)?;
        let out=Self{
            save:name("save")?, read:name("read")?,explain:name("explain")?,proposal,
            save_point:input("save-point","{name:theorem}｜{integer:block}｜{integer:slot}｜{integer:saved-at}｜{operation:event}")?,
            top:input("stack-result","{name:theorem}｜{integer:block}｜{integer:source}｜{integer:root}")?,
            saved:input("saved-results","{name:theorem}｜{integer:block}｜{integer:slot}｜{integer:saved-at}｜{integer:source}｜{integer:root}")?,
            read_point:input("read-point","{name:theorem}｜{integer:block}｜{integer:slot}｜{integer:step}｜{integer:offset}｜{integer:node}｜{integer:before}｜{operation:event}")?,
            reads:input("read-events","{name:theorem}｜{integer:block}｜{integer:slot}｜{integer:step}｜{integer:offset}｜{integer:node}｜{integer:before}")?,
        };
        let effects = data(b, ns, "effects", "relation")?;
        if effects.keys
            != Table::parse(
                "header.relation",
                "{operation:event}｜{stack:effect}｜{role:from}",
            )?
            .keys
        {
            return Err(bad("invalid effects schema"));
        }
        for (root, left, right, skip) in [
            (&out.save, &out.save_point, &out.top, 2),
            (&out.read, &out.read_point, &out.saved, 3),
        ] {
            let mut expected = left.keys.clone();
            expected.extend_from_slice(&right.keys[skip..]);
            expected.extend_from_slice(&effects.keys[1..]);
            if sets.visit_with(root, &[], |_| Ok(false))? != expected {
                return Err(bad("invalid sharing plan schema"));
            }
        }
        sets.visit_with(&out.explain, &[], |_| Ok(false))?;
        Ok(out)
    }
    // An effect may select an already checked origin. It may not invent a node.
    pub fn save(
        &self,
        base: &Base,
        p: Position,
        slot: usize,
        offset: usize,
        root: usize,
    ) -> Result<Vec<String>> {
        let source = p.top.ok_or_else(|| bad("save without a result"))?;
        let b = p.block.to_string();
        let point = one(
            self.save_point.clone(),
            fields([p.goal, &b, &slot.to_string(), &offset.to_string(), "save"]),
        );
        let top = one(
            self.top.clone(),
            fields([p.goal, &b, &source.to_string(), &root.to_string()]),
        );
        let t = base.applications().substitution().sets().evaluate(
            &self.save,
            &[("save-point", &point), ("stack-result", &top)],
        )?;
        let r = single(&t)?;
        if r[..5] != point.rows[0] || r[5..7] != top.rows[0][2..] || r[7..] != ["keep", "source"] {
            return Err(bad("unsafe save effect"));
        }
        let mut saved = r[..4].to_vec();
        saved.extend_from_slice(&r[5..7]);
        Ok(saved)
    }

    pub fn read(
        &self,
        base: &Base,
        p: Position,
        slot: usize,
        offset: usize,
        saved: &[String],
    ) -> Result<(Vec<String>, usize, usize)> {
        let point = one(
            self.read_point.clone(),
            fields([
                p.goal,
                &p.block.to_string(),
                &slot.to_string(),
                &p.step.to_string(),
                &offset.to_string(),
                &p.next_node.to_string(),
                &p.height.to_string(),
                "read",
            ]),
        );
        let available = one(self.saved.clone(), saved.to_vec());
        let t = base.applications().substitution().sets().evaluate(
            &self.read,
            &[("read-point", &point), ("saved-results", &available)],
        )?;
        let r = single(&t)?;
        if r[..8] != point.rows[0]
            || r[..3] != saved[..3]
            || r[8..11] != saved[3..]
            || r[11] != "push"
        {
            return Err(bad("unsafe read effect"));
        }
        let root = r[10].parse::<usize>().map_err(bad)?;
        let producer = match r[12].as_str() {
            "source" => r[9].parse::<usize>().map_err(bad)?,
            "root" => root,
            _ => return Err(bad("unknown source selection")),
        };
        Ok((r[..7].to_vec(), producer, root))
    }
}

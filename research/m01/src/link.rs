use super::*;
use ontog_wd1::Catalog;

fn table<'a>(
    cat: &'a Catalog,
    ns: &str,
    name: &str,
    kind: &str,
    header: &str,
) -> Result<&'a Table> {
    let f = cat.get(cat.resolve(ns, name)?)?;
    if f.kind != kind || f.data.keys != Table::parse("header.relation", header)?.keys {
        return Err(bad(format!("bad schema for {name}")));
    }
    Ok(&f.data)
}
fn unique<T>(m: &mut BTreeMap<String, T>, k: &str, v: T) -> Result<()> {
    if m.insert(k.to_owned(), v).is_some() {
        return Err(bad(format!("duplicate {k}")));
    }
    Ok(())
}
fn symbol(s: &str) -> Result<String> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_graphic() && b != b'$') {
        return Err(bad(format!("not a math symbol {s}")));
    }
    Ok(s.to_owned())
}
fn distinct(s: &str, declared: impl Fn(&str) -> bool) -> Result<Vec<String>> {
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for v in s.split_ascii_whitespace() {
        if !declared(v) || !seen.insert(v) {
            return Err(bad(format!("invalid distinct group {s}")));
        }
        out.push(v.to_owned());
    }
    if out.len() < 2 {
        return Err(bad("expected two or more distinct variables"));
    }
    Ok(out)
}
impl Machine {
    pub fn load(root: impl AsRef<Path>, ns: &str) -> Result<Self> {
        Self::from_bundle(ontog_wd1::Bundle::load(root)?, ns)
    }
    pub fn from_bundle(bundle: ontog_wd1::Bundle, ns: &str) -> Result<Self> {
        let sets = Sets::from_bundle(bundle, ns)?;
        let cat = &sets.bundle().catalog;
        let spec = &cat.get(cat.resolve(ns, "substitution")?)?.data;
        let name = |role| spec.one(&[], role);
        let facts = |role, h| table(cat, ns, name(role)?, "relation", h);
        let mut inputs = BTreeMap::new();
        for (n, h) in [
            ("slots", "{variable:formal}｜{type:sort}"),
            ("given", "{variable:formal}｜{type:sort}｜{integer:first}"),
            ("other", "{variable:formal}｜{integer:second}"),
            ("identity", "{integer:first}｜{integer:second}"),
            (
                "tokens",
                "{variable:formal}｜{integer:position}｜{symbol:symbol}",
            ),
            ("alphabet", "{symbol:symbol}"),
            ("variables", "{symbol:symbol}"),
            ("left-group", "{group:group}｜{symbol:left}"),
            ("right-group", "{group:group}｜{symbol:right}"),
            ("left-use", "{pair:pair}｜{symbol:left}"),
            ("right-use", "{pair:pair}｜{symbol:right}"),
            ("diagonal", "{symbol:left}｜{symbol:right}"),
        ] {
            let t = table(cat, ns, n, "relation", h)?;
            if !t.rows.is_empty() {
                return Err(bad(format!("input {n} must be empty")));
            }
            inputs.insert(n.to_owned(), t.clone());
        }
        let sorts = facts("types", "{type:sort}")?
            .column("sort")?
            .into_iter()
            .map(symbol)
            .collect::<Result<BTreeSet<_>>>()?;
        let mut constants = sorts.clone();
        for c in facts("constants", "{symbol:symbol}")?.column("symbol")? {
            constants.insert(symbol(c)?);
        }
        let mut vars = BTreeMap::new();
        for r in &facts("variables", "{symbol:symbol}｜{type:sort}")?.rows {
            let v = symbol(&r[0])?;
            if !sorts.contains(&r[1]) || constants.contains(&v) {
                return Err(bad("ill-formed variable declaration"));
            }
            unique(&mut vars, &v, r[1].clone())?;
        }
        for v in vars.keys() {
            inputs
                .get_mut("variables")
                .unwrap()
                .rows
                .push(vec![v.clone()]);
            inputs
                .get_mut("diagonal")
                .unwrap()
                .rows
                .push(vec![v.clone(), v.clone()]);
        }
        for a in constants.iter().chain(vars.keys()) {
            inputs
                .get_mut("alphabet")
                .unwrap()
                .rows
                .push(vec![a.clone()]);
        }
        let mut patterns = BTreeMap::new();
        for r in &facts(
            "patterns",
            "{pattern:name}｜{reading:reading}｜{template:expression}",
        )?
        .rows
        {
            unique(
                &mut patterns,
                &r[0],
                Pattern::compile(
                    &r[1],
                    &r[2],
                    &sorts,
                    &constants,
                    &vars,
                    inputs["slots"].clone(),
                )?,
            )?;
        }
        let mut contexts = BTreeMap::new();
        for r in &facts("contexts", "{context:context}")?.rows {
            unique(&mut contexts, &r[0], vec![])?;
        }
        for r in &facts("active", "{context:context}｜{sequence:distinct}")?.rows {
            contexts
                .get_mut(&r[0])
                .ok_or_else(|| bad("undeclared context"))?
                .push(distinct(&r[1], |v| vars.contains_key(v))?);
        }
        for r in &facts("restrictions", "{pattern:pattern}｜{sequence:distinct}")?.rows {
            let p = patterns
                .get_mut(&r[0])
                .ok_or_else(|| bad("undeclared pattern"))?;
            let group = distinct(&r[1], |v| p.slots.rows.iter().any(|x| x[0] == v))?;
            p.groups.push(group);
        }
        let mut images = BTreeMap::new();
        for r in &facts("images", "{sequence:name}｜{sequence:expression}")?.rows {
            unique(&mut images, &r[0], r[1].clone())?;
        }
        let mut maps = BTreeMap::new();
        for r in &facts("maps", "{map:map}｜{variable:formal}｜{sequence:image}")?.rows {
            lookup(&images, &r[2])?;
            maps.entry(r[0].clone())
                .or_insert_with(Vec::new)
                .push((r[1].clone(), r[2].clone()));
        }
        let mut cases = BTreeMap::new();
        for r in &facts(
            "cases",
            "{case:name}｜{pattern:pattern}｜{map:map}｜{context:context}",
        )?
        .rows
        {
            lookup(&patterns, &r[1])?;
            lookup(&maps, &r[2])?;
            lookup(&contexts, &r[3])?;
            unique(&mut cases, &r[0], r.clone())?;
        }
        let checks = table(
            cat,
            ns,
            name("checks")?,
            "schemeta",
            "{phase:phase}｜{relation:counterexample}｜{reason:reason}",
        )?
        .rows
        .clone();
        let phases = ["binding", "sequence", "distinct"];
        if phases
            .iter()
            .any(|phase| !checks.iter().any(|r| r[0] == *phase))
        {
            return Err(bad("incomplete policy"));
        }
        for r in &checks {
            if !phases.contains(&r[0].as_str()) {
                return Err(bad("unknown validation phase"));
            }
            sets.visit_with(&r[1], &[], |_| Ok(false))?;
        }
        let occurrences = name("occurrences")?.to_owned();
        if sets.visit_with(&occurrences, &[], |_| Ok(false))?
            != Table::parse("header.relation", "{variable:formal}｜{symbol:symbol}")?.keys
        {
            return Err(bad("invalid occurrence columns"));
        }
        let mut draws = BTreeMap::new();
        for r in &facts(
            "draws",
            "{pattern:pattern}｜{context:context}｜{vocabulary:root}",
        )?
        .rows
        {
            let p = lookup(&patterns, &r[0])?;
            lookup(&contexts, &r[1])?;
            let id = sets.bundle().engine()?.id(cat.resolve(ns, &r[2])?)?;
            let mut tags = vec![];
            for row in &p.slots.rows {
                tags.push(format!("{}:{}", cat.resolve(ns, &row[1])?, row[0]));
            }
            unique(&mut draws, &r[0], (r[1].clone(), id, tags))?;
        }
        Ok(Self {
            sets,
            patterns,
            images,
            maps,
            cases,
            contexts,
            checks,
            occurrences,
            draws,
            inputs,
        })
    }
}

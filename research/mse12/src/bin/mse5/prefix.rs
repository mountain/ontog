//! Read partial bindings as ordinary WD1 facts. Only certified affine
//! projections can reject a prefix. The original solver decides acceptance.
use super::*;
use ontog_wd1::{Bundle, Catalog, Numbers};

// Bundle::load has validated the lock. Keep the existing decimal draw and
// stack contracts. Neither the questions nor the propagation policy is pinned here.
pub(super) fn supported(dir: &Path, c: &Catalog) -> Option<()> {
    let known = Table::parse(
        "profile.schemeta",
        include_str!("../../../bench/mse5/prefix-profile.schemeta"),
    )
    .ok()?;
    let lock = Table::parse(
        "libraries.schemeta",
        &std::fs::read_to_string(dir.join("libraries.schemeta")).ok()?,
    )
    .ok()?;
    for r in known.rows {
        (lock.one(&[("space", &r[0])], "digest").ok()? == r[1]).then_some(())?;
    }
    let imports = Table::parse(
        "imports.schemeta",
        include_str!("../../../examples/queries/data/imports.schemeta"),
    )
    .ok()?;
    for r in imports.rows {
        (c.resolve("numbers", &r[0]).ok()? == r[1]).then_some(())?;
    }
    for space in ["lesson", "numbers"] {
        for name in ["parts", "choices", "links", "predicates"] {
            if c.resolve(space, &format!("{name}.schemeta")).is_ok()
                || (name != "parts" || space != "numbers") && c.resolve(space, name).is_ok()
            {
                return None;
            }
        }
    }
    (c.resolve("lesson", "integer").ok()? == "math/integer/integer.vocabulary").then_some(())
}

fn steps<'a>(c: &'a Catalog, name: &str) -> Option<Vec<&'a str>> {
    let local = |n: &str, k: &str| {
        let f = c.get(c.resolve("numbers", n).ok()?).ok()?;
        (f.space == "numbers" && f.kind == k).then_some(&f.data)
    };
    let t = local(name, "collect")?;
    (t.keys.len() == 1).then_some(())?;
    let stack = local(t.one(&[], "steps").ok()?, "stack")?;
    Some(stack.column("part").ok()?.into_iter().rev().collect())
}

// Compile a conjunction of necessary tests. A missing edge, cycle or
// unconditional rejection is never evidence of impossibility.
fn pruning(t: &Table) -> Option<bool> {
    let (mut state, mut overlap, mut congruent) = ("start", false, false);
    for _ in 0..t.rows.len() {
        let field = |k| t.one(&[("from", state)], k).ok();
        if field("no")? != "cut" {
            return None;
        }
        match field("require")? {
            "overlap" => overlap = true,
            "congruent" => congruent = true,
            _ => return None,
        }
        state = field("yes")?;
        if state == "keep" {
            return overlap.then_some(congruent);
        }
        if state == "cut" {
            return None;
        }
    }
    None
}

// No fitting from examples. First certify that the equations are affine,
// then evaluate the original WD1 law on the declared basis. Successful
// reverse propagation ensures the concrete guard is determined by its inputs.
fn observations(
    b: &Bundle,
    guard: &str,
    inputs: &[String],
    basis: &Table,
) -> Option<Vec<(Numbers, i64)>> {
    let c = &b.catalog;
    let id = |n: &str| c.resolve("numbers", n).ok();
    let formulas = |k: &str| {
        let f = c.get(k).ok()?;
        let math = f.data.column("math").ok()?;
        (f.space == "numbers"
            && f.kind == "law"
            && !math.is_empty()
            && math == f.data.column("zh").ok()?)
        .then_some(math)
    };
    let mut law = None;
    let mut limits = id(guard)?;
    if c.get(limits).ok()?.kind == "collect" {
        let parts = steps(c, guard)?;
        let [split, range] = parts.as_slice() else {
            return None;
        };
        let split = id(split)?;
        limits = id(range)?;
        // A projected child can hide bindings. Check resolved identities.
        for (key, f) in &c.files {
            if key.ends_with("/outputs.schemeta") {
                for n in f.data.column("name").ok()? {
                    if [split, limits].contains(&c.resolve(&f.space, n).ok()?) {
                        return None;
                    }
                }
            }
        }
        for eq in formulas(split)? {
            match eq.split_whitespace().collect::<Vec<_>>().as_slice() {
                [_, "+", _, "=", _] => (),
                [k, "×", _, "=", _] if k.parse::<i64>().ok()? > 0 => (),
                _ => return None,
            }
        }
        law = Some(split);
    }
    let mut axes = vec![];
    for eq in formulas(limits)? {
        let (a, rest) = eq.split_once(" ≤ {n:")?;
        let (x, z) = rest.split_once("} ≤ ")?;
        let (a, z) = (a.parse::<i64>().ok()?, z.parse::<i64>().ok()?);
        if a < 1 || z < a || z > 1_000_000 || axes.iter().any(|(v, _, _)| *v == x) {
            return None;
        }
        axes.push((x, a, z));
    }
    let solve = |args: Numbers| match law {
        Some(k) => b
            .run(k, &args, &mut PyRandom::new(0))
            .ok()?
            .output
            .solution()
            .ok()?,
        None => Some(args),
    };
    if basis.keys.len() != axes.len() || basis.rows.len() != axes.len() + 1 {
        return None;
    }
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for (i, row) in basis.rows.iter().enumerate() {
        let mut args = Numbers::new();
        let mut span = None;
        for (&(name, a, z), choice) in axes.iter().zip(row) {
            let offset = match choice.as_str() {
                "lower" => 0,
                "next" if i > 0 && span.is_none() && seen.insert(name) => {
                    span = Some(z - a);
                    1
                }
                _ => return None,
            };
            args.insert(name.to_owned(), a + offset);
        }
        let v = solve(args)?;
        if i == 0 {
            let reverse = solve(
                inputs
                    .iter()
                    .map(|k| Some((k.clone(), *v.get(k)?)))
                    .collect::<Option<_>>()?,
            )?;
            if reverse != v {
                return None;
            }
        }
        out.push((v, if i == 0 { 0 } else { span? }));
    }
    Some(out)
}

struct Window {
    relative: bool,
    lo: i64,
    hi: i64,
    step: i64,
}
pub(super) struct Plan {
    tests: Vec<Vec<Window>>,
}
impl Plan {
    pub(super) fn compile(b: &Bundle, ex: &Exercise) -> Option<Self> {
        let c = &b.catalog;
        if ex.positive != ex.inputs || !(1..=2).contains(&ex.inputs.len()) {
            return None;
        }
        let get = |space: &str, n: &str| c.get(c.resolve(space, n).ok()?).ok();
        let case = &get("lesson", "exercises")?.data;
        let q = get(
            "lesson",
            case.one(&[("exercise", &ex.id)], "question").ok()?,
        )?;
        if q.space != "lesson" || q.kind != "article" || q.data.rows.len() != 1 {
            return None;
        }
        let keys = Bound::new(q.data.one(&[], "zh").ok()?, q.data.one(&[], "en").ok()?)
            .ok()?
            .keys;
        if keys.len() != ex.inputs.len() || keys.iter().any(|(t, _)| t != "integer") {
            return None;
        }
        let inputs = keys.into_iter().map(|(_, x)| x).collect::<Vec<_>>();
        let goals = steps(c, &ex.solutions)?;
        let guard = *goals.first()?;
        let exports = &get("numbers", "outputs.schemeta")?.data;
        let args = exports.one(&[("name", guard)], "inputs").ok()?;
        let cols = Table::parse("inputs.relation", args).ok()?.keys;
        if cols
            .iter()
            .any(|(t, _)| !matches!(t.as_str(), "integer" | "positive"))
            || cols.into_iter().map(|(_, x)| x).collect::<BTreeSet<_>>() != ex.inputs
        {
            return None;
        }

        let kind = &get("numbers", guard)?.kind;
        let readings = &get("propagation", "readings.schemeta")?.data;
        let policy = |k| {
            let f = get("propagation", readings.one(&[("guard", kind)], k).ok()?)?;
            (f.kind == "relation").then_some(&f.data)
        };
        let use_step = pruning(policy("pruning")?)?;
        let data = observations(b, guard, &inputs, policy("bindings")?)?;
        let mut tests: Vec<Vec<Window>> = (0..inputs.len()).map(|_| vec![]).collect();
        let projections = policy("projections")?;
        let targets = projections.column("target").ok()?;
        let anchors = projections.column("relative").ok()?;
        for (target, anchor) in targets.into_iter().zip(anchors) {
            let target = ["first", "second"].iter().position(|&k| k == target)?;
            let relative = match anchor {
                "zero" => false,
                "first" if target > 0 => true,
                _ => return None,
            };
            let name = inputs.get(target)?;
            let value = |v: &Numbers| {
                let r = if relative { *v.get(&inputs[0])? } else { 0 };
                v.get(name)?.checked_sub(r)
            };
            let x = value(&data.first()?.0)?;
            let (mut lo, mut hi, mut step) = (x, x, 0i64);
            for (values, span) in &data[1..] {
                let delta = value(values)?.checked_sub(x)?;
                let width = delta.checked_mul(*span)?;
                lo = lo.checked_add(width.min(0))?;
                hi = hi.checked_add(width.max(0))?;
                let mut d = delta.checked_abs()?;
                while d > 0 {
                    (step, d) = (d, step % d)
                }
            }
            if lo < -1_000_000 || hi > 1_000_000 {
                return None;
            }
            tests.get_mut(target)?.push(Window {
                relative,
                lo,
                hi,
                step: if use_step { step.max(1) } else { 1 },
            });
        }
        Some(Self { tests })
    }

    fn possible(&self, idx: usize, first: i64, lo: i64, hi: i64) -> bool {
        self.tests[idx].iter().all(|w| {
            let base = if w.relative { first } else { 0 };
            let start = w.lo.max(lo - base);
            let end = w.hi.min(hi - base);
            start <= end && (w.lo - start).rem_euclid(w.step) <= end - start
        })
    }
    // Only store live prefixes. On a cut the remaining choices still matter:
    // below(1) and rejection inside below(n) affect later CPython RNG words.
    pub(super) fn probe(&self, rng: &mut PyRandom) -> Result<Trace, usize> {
        rng.below(1); // one article record
        let mut digits = [[0u8; 4]; 2];
        let mut widths = [0; 2];
        let mut first = 0;
        let mut cut = None;
        for idx in 0..self.tests.len() {
            let sign = rng.below(3);
            if sign != 1 {
                cut.get_or_insert(idx);
            }
            if sign == 0 {
                rng.below(1);
                continue;
            }
            let width = rng.below(4);
            let mut place = [1, 10, 100, 1000][width];
            if cut.is_none() && !self.possible(idx, first, place, 10 * place - 1) {
                cut = Some(idx);
            }
            let mut value = 0;
            for pos in 0..=width {
                let row = rng.below(if pos == 0 { 9 } else { 10 });
                if cut.is_some() {
                    continue;
                }
                digits[idx][pos] = row as u8;
                value += (row as i64 + i64::from(pos == 0)) * place;
                if !self.possible(idx, first, value, value + place - 1) {
                    cut = Some(idx);
                }
                place /= 10;
            }
            widths[idx] = width;
            if idx == 0 {
                first = value;
            }
        }
        if let Some(idx) = cut {
            return Err(self.tests.len() - idx - 1);
        }
        // Only a surviving proposal allocates a trace. The renderer and
        // binding adapter consume the same row indices as Engine::traced.
        let children = (0..self.tests.len())
            .map(|i| {
                let row = widths[i];
                let children = digits[i][..=row]
                    .iter()
                    .map(|d| Trace {
                        row: *d as usize,
                        children: vec![],
                    })
                    .collect();
                Trace {
                    row: 1,
                    children: vec![Trace { row, children }],
                }
            })
            .collect();
        Ok(Trace { row: 0, children })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_proposal_matches_the_unfiltered_engine() -> R<()> {
        let s = Suite::load(".")?;
        let c = &s.p.bundle().catalog;
        assert!(supported(Path::new("."), c).is_some());
        let e = s.p.bundle().engine()?;
        let mut checked = 0;
        let mut hits = 0;
        let mut skipped = 0;
        let baseline = std::fs::read_to_string("reports/mse5/cycles.jsonl")?;
        for line in baseline.lines() {
            let r: serde_json::Value = serde_json::from_str(line)?;
            let ex = s.cases.iter().find(|x| x.id == r["id"]).unwrap();
            let plan = ex
                .prefix
                .get_or_init(|| Plan::compile(s.p.bundle(), ex))
                .as_ref()
                .expect("supported case");
            let mut full = PyRandom::new(r["seed"].as_u64().unwrap());
            let mut probe = full.clone();
            let attempts = r["attempts"].as_u64().unwrap();
            for step in 1..=attempts {
                let (pair, path) = e.traced(ex.question, &mut full);
                let result = plan.probe(&mut probe);
                assert_eq!(
                    full.state(),
                    probe.state(),
                    "{} seed {} step {}",
                    ex.id,
                    r["seed"],
                    step
                );
                checked += 1;
                if ex.id == "C2" {
                    let args = bindings(e, ex.question, &path)?;
                    let n = args["points"].parse::<i64>().unwrap();
                    let p = args["partner"].parse::<i64>().unwrap();
                    let first = (6..=38).contains(&n) && n % 2 == 0;
                    let both =
                        first && p % 2 == 0 && (4..=20).contains(&p) && (2..=18).contains(&(n - p));
                    assert_eq!(
                        result.as_ref().err().copied(),
                        if both {
                            None
                        } else {
                            Some(usize::from(!first))
                        }
                    );
                }
                if let Ok(trace) = result {
                    assert_eq!(trace, path);
                    assert_eq!(e.render(ex.question, &trace), pair);
                    if step == attempts {
                        assert_eq!(r["question"], serde_json::json!(pair));
                        hits += 1;
                    }
                } else {
                    assert_ne!(step, attempts);
                    skipped += 1;
                }
            }
        }
        assert_eq!((checked, hits), (265_682, 1212));
        println!("Compared {checked} complete RNG states, {skipped} cuts and {hits} first hits.");
        Ok(())
    }

    #[test]
    fn all_decimal_prefixes_cover_the_linear_domain() -> R<()> {
        let s = Suite::load(".")?;
        let ex = s.cases.iter().find(|x| x.id == "C2").unwrap();
        let plan = Plan::compile(s.p.bundle(), ex).unwrap();
        let mut pairs = 0;
        let mut accepted = 0;
        for n in 1..=9999 {
            let first = plan.possible(0, 0, n, n);
            assert_eq!(first, (6..=38).contains(&n) && n % 2 == 0);
            if !first {
                continue;
            }
            for p in 1..=9999 {
                let both = plan.possible(1, n, p, p);
                assert_eq!(
                    both,
                    p % 2 == 0 && (4..=20).contains(&p) && (2..=18).contains(&(n - p))
                );
                if !both {
                    continue;
                }
                for (i, x) in [n, p].into_iter().enumerate() {
                    let base = if x < 10 { 1 } else { 10 };
                    assert!(plan.possible(i, n, base, 10 * base - 1));
                    assert!(plan.possible(i, n, x / base * base, (x / base + 1) * base - 1));
                }
                pairs += 1;
                let r = Request {
                    case: s.ids().position(|id| id == "C2").unwrap(),
                    params: Values::from([
                        ("points".into(), n.to_string()),
                        ("partner".into(), p.to_string()),
                    ]),
                };
                accepted += s.start(&r)?.finish()?.table.rows.len();
            }
        }
        assert_eq!((pairs, accepted), (81, 53));
        Ok(())
    }

    #[test]
    fn c2_is_lazy_and_both_derived_relations_round_trip() -> R<()> {
        let s = Suite::load(".")?;
        assert!(s.cases.iter().all(|e| e.prefix.get().is_none()));
        assert!(s.construct("C2", 0, 1).is_err());
        let ex = s.cases.iter().find(|e| e.id == "C2").unwrap();
        let plan = ex.prefix.get().unwrap().as_ref().unwrap();
        let b = s.p.bundle();
        let roles = ["points".to_string(), "partner".to_string()];
        let mut windows = Table::parse(
            "windows.relation",
            "{role:target}｜{role:relative}｜{integer:lower}｜{integer:upper}｜{integer:step}",
        )?;
        for (name, tests) in roles.iter().zip(&plan.tests) {
            for w in tests {
                windows.rows.push(vec![
                    name.clone(),
                    if w.relative {
                        roles[0].clone()
                    } else {
                        "zero".into()
                    },
                    w.lo.to_string(),
                    w.hi.to_string(),
                    w.step.to_string(),
                ]);
            }
        }
        let basis = &b.catalog.get("propagation/plane.relation")?.data;
        let rows = observations(b, "allow-chord", &roles, basis).unwrap();
        let mut bindings = Table::parse(
            "bindings.relation",
            "{integer:left}｜{integer:right}｜{integer:points}｜{integer:partner}",
        )?;
        for (v, _) in rows {
            bindings.rows.push(
                bindings
                    .keys
                    .iter()
                    .map(|(_, k)| v[k].to_string())
                    .collect(),
            );
        }
        for (name, actual) in [("windows", windows), ("bindings", bindings)] {
            let file = format!("{name}.relation");
            let expected = std::fs::read_to_string(format!("reports/propagate/{file}"))?;
            assert_eq!(ontog_finite::encode(&actual)?, expected);
            assert_eq!(Table::parse(&file, &expected)?, actual);
        }
        let hit = s.construct("C2", 1, 997)?;
        assert_eq!(hit.attempts, 997);
        assert!(std::ptr::eq(
            plan,
            ex.prefix.get().unwrap().as_ref().unwrap()
        ));
        assert_eq!(
            s.cases.iter().filter(|e| e.prefix.get().is_some()).count(),
            1
        );
        Ok(())
    }

    #[test]
    fn changes_to_the_equations_change_the_projection() -> R<()> {
        let s = Suite::load(".")?;
        let ex = s.cases.iter().find(|x| x.id == "C2").unwrap();
        let mut b = Bundle::load(".")?;
        for cell in &mut b
            .catalog
            .files
            .get_mut("numbers/catalan-split.law")
            .unwrap()
            .data
            .rows[2]
        {
            *cell = cell.replace("2 ×", "3 ×");
        }
        let plan = Plan::compile(&b, ex).unwrap();
        assert!(plan.possible(0, 0, 7, 7));
        assert!(plan.possible(1, 7, 5, 5));
        assert!(!plan.possible(1, 7, 4, 4));
        assert_eq!(plan.tests[1][0].step, 3);
        assert_eq!(plan.tests[0][0].step, 1);
        // A binding row can move without changing its associated span.
        b.catalog
            .files
            .get_mut("propagation/plane.relation")
            .unwrap()
            .data
            .rows
            .swap(1, 2);
        let swapped = Plan::compile(&b, ex).unwrap();
        for n in 1..=50 {
            for p in 1..=32 {
                let keep = swapped.possible(0, 0, n, n) && swapped.possible(1, n, p, p);
                assert_eq!(
                    keep,
                    p >= 5
                        && p <= 29
                        && (p - 2) % 3 == 0
                        && (2..=18).contains(&(n - p))
                        && (n - p) % 2 == 0
                );
            }
        }
        Ok(())
    }

    #[test]
    fn projections_follow_the_laws_and_refuse_uncertain_readings() -> R<()> {
        let s = Suite::load(".")?;
        let ex = s.cases.iter().find(|x| x.id == "C2").unwrap();
        // Mutate only the test catalog used as compiler input.
        let mut b = ontog_wd1::Bundle::load(".")?;

        let sides = "numbers/allow-chord-sides.law";
        let ranges = &mut b.catalog.files.get_mut(sides).unwrap().data.rows;
        for cell in &mut ranges[0] {
            *cell = cell.replace("≤ 9", "≤ 2")
        }
        let narrowed = Plan::compile(&b, ex).unwrap();
        assert!(narrowed.possible(0, 0, 24, 24));
        assert!(!narrowed.possible(0, 0, 26, 26));
        assert!(!narrowed.possible(1, 12, 8, 8));
        let row = vec![
            "catalan-split.law".to_owned(),
            "{positive:points}".to_owned(),
            "{integer:points}".to_owned(),
        ];
        let outputs = "numbers/outputs.schemeta";
        b.catalog
            .files
            .get_mut(outputs)
            .unwrap()
            .data
            .rows
            .push(row);
        assert!(
            Plan::compile(&b, ex).is_none(),
            "alias of projected subquery"
        );
        b.catalog.files.get_mut(outputs).unwrap().data.rows.pop();
        b.catalog.files.get_mut(sides).unwrap().data.rows[0][0] = "unsupported".into();
        assert!(Plan::compile(&b, ex).is_none(), "noncanonical law");
        assert!(
            supported(Path::new("target"), &b.catalog).is_none(),
            "unlocked deployment"
        );
        Ok(())
    }
}

//! A conservative specialization of the ordinary decimal/stack profile.
//! A plan proves only impossibility. Every survivor enters the original solver.
use super::*;
use ontog_wd1::{Catalog, Definition};

// Bundle::load already validates all mounted package digests. Only specialize
// the primitive readers we understand. Questions and guard laws are *not*
// pinned here. Changes to those relations are interpreted at plan creation.
pub(super) fn supported(dir: &Path, c: &Catalog) -> Option<()> {
    let known = Table::parse(
        "prefix-profile.schemeta",
        include_str!("../../../bench/mse5/prefix-profile.schemeta"),
    )
    .ok()?;
    let lock = Table::parse(
        "libraries.schemeta",
        &std::fs::read_to_string(dir.join("libraries.schemeta")).ok()?,
    )
    .ok()?;
    for row in known.rows {
        if lock.one(&[("space", &row[0])], "digest").ok()? != row[1] {
            return None;
        }
    }
    for (name, expected) in [
        ("parts", "logic/finite/parts.schemeta"),
        ("readings", "logic/finite/readings.schemeta"),
        ("operation", "structure/operations.relation"),
        ("sum", "math/positive/sum.predicate"),
        ("product", "math/positive/product.predicate"),
        ("range", "math/positive/range.predicate"),
        ("ratio", "math/positive/ratio.predicate"),
        ("square", "math/positive/square.predicate"),
    ] {
        if c.resolve("numbers", name).ok()? != expected {
            return None;
        }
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

fn definition<'a>(c: &'a Catalog, name: &str, kind: &str) -> Option<&'a Definition> {
    let f = c.get(c.resolve("numbers", name).ok()?).ok()?;
    (f.space == "numbers" && f.kind == kind).then_some(f)
}

// In this profile a collect reading executes all stack entries from the top.
// Only the leading required goal is eligible for promotion out of the solver.
fn steps<'a>(c: &'a Catalog, name: &str) -> Option<Vec<&'a str>> {
    let t = &definition(c, name, "collect")?.data;
    if t.keys.len() != 1 {
        return None;
    }
    let s = definition(c, t.one(&[], "steps").ok()?, "stack")?;
    let mut goals = s.data.column("part").ok()?;
    goals.reverse();
    Some(goals)
}

#[derive(Clone, Copy, Debug)]
struct Interval {
    lo: i64,
    hi: i64,
    stride: i64,
}
impl Interval {
    // Every value is congruent to lo modulo stride. Enclosing a few
    // unreachable values is harmless. Never reject an actual completion.
    fn intersects(self, lo: i64, hi: i64) -> bool {
        let start = self.lo.max(lo);
        let end = self.hi.min(hi);
        start <= end && (self.lo - start).rem_euclid(self.stride) <= end - start
    }
}

#[derive(Clone, Copy, Default)]
struct Form {
    constant: i64,
    coef: [i64; 2],
}
impl Form {
    fn plus(self, b: Self, k: i64) -> Option<Self> {
        let f = |x: i64, y: i64| x.checked_add(k.checked_mul(y)?);
        Some(Self {
            constant: f(self.constant, b.constant)?,
            coef: [f(self.coef[0], b.coef[0])?, f(self.coef[1], b.coef[1])?],
        })
    }
    fn project(self, bounds: &[(i64, i64)]) -> Option<Interval> {
        let (mut lo, mut hi, mut gcd) = (self.constant, self.constant, 0i64);
        for (a, &(l, h)) in self.coef.into_iter().zip(bounds) {
            let (x, y) = (a.checked_mul(l)?, a.checked_mul(h)?);
            lo = lo.checked_add(x.min(y))?;
            hi = hi.checked_add(x.max(y))?;
            let mut b = a.checked_abs()?;
            while b != 0 {
                (gcd, b) = (b, gcd % b);
            }
        }
        // Retain headroom for offsetting one signed decimal slot at runtime.
        (lo >= -1_000_000 && hi <= 1_000_000).then_some(Interval {
            lo,
            hi,
            stride: gcd.max(1),
        })
    }
}

fn role(s: &str) -> Option<&str> {
    s.strip_prefix("{n:")?
        .strip_suffix('}')
        .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}
fn literal(s: &str) -> Option<i64> {
    let n = s.parse::<i64>().ok()?;
    ((1..=1_000_000).contains(&n) && n.to_string() == s).then_some(n)
}
fn formulas(f: &Definition) -> Option<Vec<&str>> {
    let math = f.data.column("math").ok()?;
    (!math.is_empty() && math == f.data.column("zh").ok()?).then_some(math)
}

// Recognize a closed subset of the pinned bilingual numeric predicates.
// A range supplies a free variable. Propagate sums and constant multiples
// symbolically. There is no loop over the values in a range.
fn project(c: &Catalog, guard: &str, inputs: &[String]) -> Option<Vec<Interval>> {
    let (equations, ranges) = if let Some(f) = definition(c, guard, "law") {
        (vec![], formulas(f)?)
    } else {
        let goals = steps(c, guard)?;
        let [a, b] = goals.as_slice() else {
            return None;
        };
        // A projected subquery could hide or rename an intermediate variable.
        let internal = [c.resolve("numbers", a).ok()?, c.resolve("numbers", b).ok()?];
        for (id, f) in &c.files {
            if id.ends_with("/outputs.schemeta") {
                for name in f.data.column("name").ok()? {
                    if internal.contains(&c.resolve(&f.space, name).ok()?) {
                        return None;
                    }
                }
            }
        }
        (
            formulas(definition(c, a, "law")?)?,
            formulas(definition(c, b, "law")?)?,
        )
    };
    let mut bounds = vec![];
    let mut forms = BTreeMap::new();
    for s in ranges {
        let (a, tail) = s.split_once(" ≤ ")?;
        let (x, b) = tail.split_once(" ≤ ")?;
        let (a, x, b) = (literal(a)?, role(x)?, literal(b)?);
        if bounds.len() == 2 || a > b {
            return None;
        }
        let mut v = Form::default();
        v.coef[bounds.len()] = 1;
        if forms.insert(x, v).is_some() {
            return None;
        }
        bounds.push((a, b));
    }
    let mut pending = vec![];
    for s in equations {
        let (lhs, z) = s.split_once(" = ")?;
        let (a, mul, b) = if let Some((a, b)) = lhs.split_once(" + ") {
            (a, false, b)
        } else {
            let (a, b) = lhs.split_once(" × ")?;
            literal(a)?;
            (a, true, b)
        };
        pending.push((a, mul, b, role(z)?));
    }
    // Ensure that the ordinary solver can bind every operand from the
    // supplied inputs too. An underdetermined law is an error, never a cut.
    let mut known: BTreeSet<_> = inputs.iter().map(String::as_str).collect();
    loop {
        let before = known.len();
        for &(a, _, b, z) in &pending {
            let mut missing = [role(a), role(b), Some(z)]
                .into_iter()
                .flatten()
                .filter(|v| !known.contains(v));
            if let (Some(x), None) = (missing.next(), missing.next()) {
                known.insert(x);
            }
        }
        if known.len() == before {
            break;
        }
    }
    if forms.keys().any(|x| !known.contains(x)) {
        return None;
    }
    while !pending.is_empty() {
        let term = |s: &str| {
            literal(s)
                .map(|constant| Form {
                    constant,
                    ..Default::default()
                })
                .or_else(|| forms.get(role(s)?).copied())
        };
        let at = pending
            .iter()
            .position(|(a, _, b, _)| term(a).is_some() && term(b).is_some())?;
        let (a, mul, b, z) = pending.swap_remove(at);
        if !known.contains(z) {
            return None;
        }
        let v = if mul {
            Form::default().plus(term(b)?, literal(a)?)?
        } else {
            term(a)?.plus(term(b)?, 1)?
        };
        if forms.insert(z, v).is_some() {
            return None;
        }
    }
    let first = *forms.get(inputs[0].as_str())?;
    let mut out = vec![first.project(&bounds)?];
    if inputs.len() == 2 {
        let second = *forms.get(inputs[1].as_str())?;
        out.push(second.project(&bounds)?);
        out.push(second.plus(first, -1)?.project(&bounds)?);
    }
    Some(out)
}

pub(super) struct Plan {
    slots: usize,
    constraints: Vec<Interval>,
}

impl Plan {
    pub(super) fn compile(c: &Catalog, ex: &Exercise) -> Option<Self> {
        if ex.positive != ex.inputs || !(1..=2).contains(&ex.inputs.len()) {
            return None;
        }
        let case = &c.get(c.resolve("lesson", "exercises").ok()?).ok()?.data;
        let name = case.one(&[("exercise", &ex.id)], "question").ok()?;
        let q = c.get(c.resolve("lesson", name).ok()?).ok()?;
        if q.space != "lesson" || q.kind != "article" || q.data.rows.len() != 1 {
            return None;
        }
        // Slot order comes from the actual bilingual template, never from a
        // sorted map or from the order of the query's argument declaration.
        let keys = Bound::new(q.data.one(&[], "zh").ok()?, q.data.one(&[], "en").ok()?)
            .ok()?
            .keys;
        if keys.len() != ex.inputs.len() || keys.iter().any(|(t, _)| t != "integer") {
            return None;
        }
        let inputs = keys.into_iter().map(|(_, x)| x).collect::<Vec<_>>();
        let goals = steps(c, &ex.solutions)?;
        let guard = goals.first()?;
        let exports = &definition(c, "outputs.schemeta", "schemeta")?.data;
        let args = exports.one(&[("name", guard)], "inputs").ok()?;
        let arg_types = Table::parse("guard.relation", args).ok()?.keys;
        if arg_types
            .iter()
            .any(|(t, _)| !matches!(t.as_str(), "positive" | "integer"))
            || arg_types
                .into_iter()
                .map(|(_, x)| x)
                .collect::<BTreeSet<_>>()
                != ex.inputs
        {
            return None;
        }
        let constraints = project(c, guard, &inputs)?;
        Some(Self {
            slots: inputs.len(),
            constraints,
        })
    }
    fn possible(&self, idx: usize, first: i64, lo: i64, hi: i64) -> bool {
        self.constraints[idx].intersects(lo, hi)
            && (idx == 0 || self.constraints[2].intersects(lo - first, hi - first))
    }
    // Only store live prefixes. On a cut the remaining choices still matter:
    // below(1) and rejection inside below(n) affect later CPython RNG words.
    pub(super) fn probe(&self, rng: &mut PyRandom) -> Result<Trace, usize> {
        rng.below(1); // one article record
        let mut digits = [[0u8; 4]; 2];
        let mut widths = [0; 2];
        let mut first = 0;
        let mut cut = None;
        for idx in 0..self.slots {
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
            return Err(self.slots - idx - 1);
        }
        // Only a surviving proposal allocates a trace. The renderer and
        // binding adapter consume the same row indices as Engine::traced.
        let children = (0..self.slots)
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
                .get_or_init(|| Plan::compile(c, ex))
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
        let plan = Plan::compile(&s.p.bundle().catalog, ex).unwrap();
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
    fn projections_follow_the_laws_and_refuse_uncertain_readings() -> R<()> {
        let s = Suite::load(".")?;
        let ex = s.cases.iter().find(|x| x.id == "C2").unwrap();
        // Mutate only the test catalog used as compiler input.
        let mut b = ontog_wd1::Bundle::load(".")?;
        let c = &mut b.catalog;
        let sides = "numbers/allow-chord-sides.law";
        let ranges = &mut c.files.get_mut(sides).unwrap().data.rows;
        for cell in &mut ranges[0] {
            *cell = cell.replace("≤ 9", "≤ 2")
        }
        let narrowed = Plan::compile(c, ex).unwrap();
        assert!(narrowed.possible(0, 0, 24, 24));
        assert!(!narrowed.possible(0, 0, 26, 26));
        assert!(!narrowed.possible(1, 12, 8, 8));
        let row = vec![
            "catalan-split.law".to_owned(),
            "{positive:points}".to_owned(),
            "{integer:points}".to_owned(),
        ];
        let outputs = "numbers/outputs.schemeta";
        c.files.get_mut(outputs).unwrap().data.rows.push(row);
        assert!(
            Plan::compile(c, ex).is_none(),
            "alias of projected subquery"
        );
        c.files.get_mut(outputs).unwrap().data.rows.pop();
        c.files.get_mut(sides).unwrap().data.rows[0][0] = "unsupported".into();
        assert!(Plan::compile(c, ex).is_none(), "noncanonical law");
        assert!(
            supported(Path::new("target"), c).is_none(),
            "unlocked deployment"
        );
        Ok(())
    }
}

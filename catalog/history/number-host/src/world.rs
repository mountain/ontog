//! A finite host for existing WD1 tables. No additional template parser.
use ontog::PyRandom;
use ontog_wd1::{Bundle, Numbers, Table};
use serde_json::{json, Value};
use std::path::Path;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const POS: &str = "math/positive";
pub const LIMIT: i64 = 999;

pub struct World {
    pub bundle: Bundle,
    rng: PyRandom,
    domain: Vec<i64>,
}

pub fn table<'a>(b: &'a Bundle, ns: &str, key: &str) -> Result<&'a Table> {
    Ok(&b.catalog.get(b.catalog.resolve(ns, key)?)?.data)
}
pub fn truth(b: bool) -> &'static str {
    if b {
        "true"
    } else {
        "false"
    }
}
fn boolean(s: &str) -> Result<bool> {
    Ok(s.parse()?)
}

#[derive(Debug)]
pub struct Report {
    pub matches: Vec<(i64, i64)>,
    pub category: String,
}
impl World {
    pub fn load(root: impl AsRef<Path>) -> Result<Self> {
        let bundle = Bundle::load(root)?;
        let mut w = Self {
            bundle,
            rng: PyRandom::new(0),
            domain: Vec::new(),
        };
        let first = table(&w.bundle, POS, "boundary")?
            .one(&[], "first")?
            .parse()?;
        if first != 1 {
            return Err("incomplete positive domain".into());
        }
        w.domain.push(first);
        Ok(w)
    }
    pub fn ensure(&mut self, last: i64) -> Result<()> {
        if !(1..=LIMIT).contains(&last) {
            return Err("expected a positive integer from 1 through 999".into());
        }
        let step = table(&self.bundle, POS, "boundary")?
            .one(&[], "step")?
            .to_owned();
        while let Some(&x) = self.domain.last() {
            if x >= last {
                break;
            }
            let row = self
                .solve(&step, &[("x", x)])?
                .ok_or("successor conflict")?;
            let y = *row.get("y").ok_or("successor missing")?;
            if y != x + 1 {
                return Err("nonconsecutive domain".into());
            }
            self.domain.push(y);
        }
        Ok(())
    }
    pub fn solve(&mut self, name: &str, values: &[(&str, i64)]) -> Result<Option<Numbers>> {
        let id = self.bundle.catalog.resolve(POS, name)?;
        let given = values.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        let result = self.bundle.run(id, &given, &mut self.rng)?;
        if !result.draws.is_empty() {
            return Err("a deterministic law made a random choice".into());
        }
        // Propagation stalls and malformed tables remain errors.
        Ok(result.output.solution()?)
    }
    fn hit(&mut self, law: &str, n: i64, d: i64) -> Result<Option<i64>> {
        match self.solve(law, &[("n", n), ("d", d)])? {
            None => Ok(None),
            Some(r) => Ok(Some(*r.get("q").ok_or("missing witness")?)),
        }
    }
    pub fn logic(&self, op: &str, x: bool, y: Option<bool>) -> Result<bool> {
        let mut bindings = vec![("x", truth(x))];
        if let Some(v) = y {
            bindings.push(("y", truth(v)))
        }
        boolean(table(&self.bundle, POS, op)?.one(&bindings, "out")?)
    }
    // Visit each distinct candidate in the certified prefix exactly once.
    // A hit drives one table transition. Neither the threshold nor the
    // category of an accepting state is encoded in the host.
    pub fn describe(&mut self, n: i64, mut visit: impl FnMut(i64, Option<i64>)) -> Result<Report> {
        self.ensure(n)?;
        let spec = table(&self.bundle, POS, "evidence")?.clone();
        let law = spec.one(&[], "relation")?;
        let step = spec.one(&[], "step")?;
        let readout = spec.one(&[], "interpret")?;
        let mut state = spec.one(&[], "start")?.to_string();
        let mut matches = Vec::new();
        for i in 0..n as usize {
            let d = self.domain[i];
            let q = self.hit(law, n, d)?;
            visit(d, q);
            if let Some(q) = q {
                state = table(&self.bundle, POS, step)?
                    .one(&[("before", &state)], "after")?
                    .into();
                matches.push((d, q));
            }
        }
        let category = table(&self.bundle, POS, readout)?
            .one(&[("amount", &state)], "kind")?
            .into();
        Ok(Report { matches, category })
    }
    // Independent check of the classroom definition, using the C7 witness
    // and truth tables. No assumption that an unspecified fact is false.
    pub fn alternative(&mut self, n: i64) -> Result<bool> {
        self.ensure(n)?;
        let eligible = self.solve("eligible", &[("n", n)])?.is_some();
        let mut found = false;
        for i in 0..n as usize {
            let witness = self.hit("nontrivial", n, self.domain[i])?.is_some();
            found = self.logic("or", found, Some(witness))?;
            if found {
                break;
            }
        }
        self.logic("and", eligible, Some(self.logic("not", found, None)?))
    }
    pub fn ask(&mut self, text: &str, lang: &str) -> Result<Value> {
        let (op, property, n, d) = self.parse(text, lang)?;
        let mut checked = vec![];
        let mut visits = 0;
        let mut witnesses = vec![];
        let answer = match op.as_str() {
            "all" => {
                self.ensure(n)?;
                let mut values = Vec::new();
                for i in 0..n as usize {
                    let d = self.domain[i];
                    visits += 1;
                    if let Some(q) = self.hit(&property, n, d)? {
                        values.push(d);
                        witnesses.push([d, q]);
                    }
                }
                json!(values)
            }
            "decide" => {
                let d = d.ok_or("missing d")?;
                if n <= 0 || d <= 0 {
                    return Err("positive divisor and dividend required".into());
                }
                let q = self.hit(&property, n, d)?;
                visits = 1;
                if let Some(q) = q {
                    witnesses.push([d, q]);
                }
                json!(q.is_some())
            }
            "classify" | "greatest" => {
                let mut result = None;
                if n > 0 {
                    self.ensure(n)?;
                    for i in (0..n as usize).rev() {
                        let x = self.domain[i];
                        let r = self.describe(x, |_, _| visits += 1)?;
                        checked.push(json!({"n":x,"category":r.category,"divisors":r.matches.iter().map(|p|p.0).collect::<Vec<_>>() }));
                        if r.category == property {
                            result = Some(x);
                            break;
                        }
                        if op == "classify" {
                            break;
                        }
                    }
                }
                if op == "classify" {
                    json!(result.is_some())
                } else {
                    json!(result)
                }
            }
            _ => return Err("unknown finite query".into()),
        };
        Ok(
            json!({"question":text,"answer":answer,"checked":checked,"law_calls":visits,"witnesses":witnesses}),
        )
    }
    fn parse(&self, text: &str, lang: &str) -> Result<(String, String, i64, Option<i64>)> {
        let query = match lang {
            "zh" => (Some(text), None),
            "en" => (None, Some(text)),
            _ => return Err("expected zh or en".into()),
        };
        let b = &self.bundle;
        let g = b.engine()?;
        let mut answer = None;
        let spec = table(b, "lesson", "requests")?;
        let int = b.catalog.resolve("lesson", "integer")?;
        for form in spec.column("question")? {
            let id = g.id(b.catalog.resolve("lesson", form)?)?;
            let f = g.reverse(id, query.0, query.1)?;
            let Some(path) = f.first() else { continue };
            if f.count().to_string() != "1" || answer.is_some() {
                return Err("ambiguous question".into());
            }
            let m = g.bindings(id, &path);
            let number = |k: &str| -> Result<Option<i64>> {
                m.get(&format!("{int}:{k}"))
                    .map(|v| Ok(v[1].parse()?))
                    .transpose()
            };
            let filter = [("question", form)];
            answer = Some((
                spec.one(&filter, "operation")?.into(),
                spec.one(&filter, "property")?.into(),
                number("n")?.ok_or("missing n")?,
                number("d")?,
            ));
        }
        answer.ok_or_else(|| "no exact question template matched".into())
    }
}

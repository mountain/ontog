//! A bilingual adapter over the existing trace engine and a resumable WD1 session.
//! No problem ids, mathematical tests, or answer strings live here.
use ontog::{bound::Bound, Engine, Pair, PyRandom, Trace};
use ontog_finite::{Answer, Program, Session};
use ontog_wd1::Table;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::Path,
};

#[path = "domain.rs"]
mod domain;
#[path = "prefix.rs"]
mod prefix;

pub type R<T> = io::Result<T>;
pub type Values = BTreeMap<String, String>;
pub type Input<'a> = [Option<&'a str>; 2];

pub fn invalid(s: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, s.to_string())
}
fn ensure(condition: bool, message: &str) -> R<()> {
    if condition {
        Ok(())
    } else {
        Err(invalid(message))
    }
}
pub fn both(x: &Pair) -> Input<'_> {
    [Some(&x[0]), Some(&x[1])]
}
pub fn mono<'a>(lang: &str, text: &'a str) -> R<Input<'a>> {
    match lang {
        "zh" => Ok([Some(text), None]),
        "en" => Ok([None, Some(text)]),
        _ => Err(invalid("expected zh or en")),
    }
}

struct Exercise {
    id: String,
    question: usize,
    solutions: String,
    reply: usize,
    format: Bound,
    single: bool,
    inputs: BTreeSet<String>,
    positive: BTreeSet<String>,
    outputs: Vec<String>,
    prefix: std::cell::OnceCell<Option<prefix::Plan>>,
}
impl Exercise {
    fn typed(&self, args: &Values) -> bool {
        self.positive.iter().all(|name| {
            args.get(name)
                .is_some_and(|x| x != "0" && !x.starts_with('-'))
        })
    }
}
pub struct Suite {
    p: Program,
    specialize: bool,
    algebra: std::cell::OnceCell<Option<std::rc::Rc<domain::Algebra>>>,
    cases: Vec<Exercise>,
}
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Request {
    case: usize,
    pub params: Values,
}
pub struct Draw<'a> {
    pub attempts: usize,
    pub entered: usize,
    pub prefix_cuts: usize,
    pub skipped_slots: usize,
    pub pair: Pair,
    pub request: Request,
    pub session: Session<'a>,
}
fn bindings(e: &Engine, key: usize, path: &Trace) -> R<Values> {
    let mut values = Values::new();
    for (k, [z, a]) in e.bindings(key, path) {
        let (_, role) = k.rsplit_once(':').ok_or_else(|| invalid("unnamed slot"))?;
        ensure(
            z == a && a.parse::<i64>().is_ok_and(|n| n.to_string() == a),
            "expected a canonical bilingual integer",
        )?;
        ensure(
            values.insert(role.to_owned(), a).is_none(),
            "duplicate role",
        )?;
    }
    Ok(values)
}
fn unique(e: &Engine, key: usize, [zh, en]: Input<'_>) -> R<Option<Trace>> {
    let forest = e.reverse(key, zh, en)?;
    if forest.is_empty() {
        return Ok(None);
    }
    if forest.count().to_string() != "1" {
        return Ok(None);
    }
    Ok(forest.first())
}
fn roles(columns: &str) -> R<Vec<String>> {
    Ok(Table::parse("roles.relation", columns)?
        .keys
        .into_iter()
        .map(|(_, r)| r)
        .collect())
}
fn form_roles(b: &Bound) -> BTreeSet<String> {
    b.keys.iter().map(|(_, r)| r.clone()).collect()
}
impl Suite {
    pub fn load(dir: impl AsRef<Path>) -> R<Self> {
        let dir = dir.as_ref();
        let p = Program::load(dir)?;
        let c = &p.bundle().catalog;
        let e = p.bundle().engine()?;
        let file = |space: &str, name: &str| c.get(c.resolve(space, name)?);
        let registry = &file("lesson", "exercises")?.data;
        let projections = &file("numbers", "outputs.schemeta")?.data;
        let mut cases = vec![];
        for id in registry.column("exercise")? {
            let get = |field| registry.one(&[("exercise", id)], field);
            let q = get("question")?;
            let a = get("reply")?;
            let solutions = get("solutions")?.to_owned();
            let single = match get("cardinality")? {
                "one" => true,
                "all" => false,
                _ => return Err(invalid("unknown answer cardinality")),
            };
            let columns = |field| projections.one(&[("name", &solutions)], field);
            let types = Table::parse("inputs.relation", columns("inputs")?)?.keys;
            let mut positive = BTreeSet::new();
            let mut inputs = BTreeSet::new();
            for (ty, k) in types {
                ensure(
                    matches!(ty.as_str(), "integer" | "positive"),
                    "expected numeric input",
                )?;
                if ty == "positive" {
                    positive.insert(k.clone());
                }
                inputs.insert(k);
            }
            let outputs = roles(columns("columns")?)?;
            let mut required = inputs.clone();
            for k in &outputs {
                ensure(required.insert(k.clone()), "input/output role collision")?
            }
            let reply = &file("lesson", a)?.data;
            ensure(reply.rows.len() == 1, "expected one answer pattern per row")?;
            let form = |row: &[String]| -> R<Bound> {
                ensure(row.len() == 2, "expected bilingual pattern")?;
                ensure(
                    form_roles(&Bound::new(&row[0], &row[0])?)
                        == form_roles(&Bound::new(&row[1], &row[1])?),
                    "each language must carry every role",
                )?;
                Bound::new(&row[0], &row[1])
            };
            let format = form(&reply.rows[0])?;
            ensure(
                form_roles(&format) == required,
                "answer must carry every input and output",
            )?;
            for row in &file("lesson", q)?.data.rows {
                ensure(
                    form_roles(&form(row)?) == inputs,
                    "question roles differ from query inputs",
                )?;
            }
            cases.push(Exercise {
                id: id.to_owned(),
                question: e.id(c.resolve("lesson", q)?)?,
                solutions,
                reply: e.id(c.resolve("lesson", a)?)?,
                format,
                single,
                inputs,
                positive,
                outputs,
                prefix: Default::default(),
            });
        }
        ensure(!cases.is_empty(), "no exercises")?;
        let specialize = std::env::var_os("ONTOG_PREFIX").as_deref()
            != Some(std::ffi::OsStr::new("off"))
            && prefix::supported(dir, c).is_some();
        Ok(Self {
            p,
            cases,
            specialize,
            algebra: Default::default(),
        })
    }
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.cases.iter().map(|x| x.id.as_str())
    }
    pub fn name(&self, r: &Request) -> &str {
        &self.cases[r.case].id
    }
    fn match_question(&self, [zh, en]: Input<'_>) -> R<Request> {
        let e = self.p.bundle().engine()?;
        let mut found = None;
        for (case, ex) in self.cases.iter().enumerate() {
            let forest = e.reverse(ex.question, zh, en)?;
            if forest.is_empty() {
                continue;
            }
            ensure(
                found.is_none() && forest.count().to_string() == "1",
                "ambiguous question",
            )?;
            let path = forest.first().ok_or_else(|| invalid("missing path"))?;
            let params = bindings(e, ex.question, &path)?;
            ensure(params.keys().eq(ex.inputs.iter()), "incomplete question")?;
            found = Some(Request { case, params });
        }
        found.ok_or_else(|| invalid("no exact question template matched"))
    }
    // Each monolingual form must stand on its own. A shared path is required too.
    pub fn parse(&self, question: Input<'_>) -> R<Request> {
        let result = self.match_question(question)?;
        if let [Some(z), Some(a)] = question {
            ensure(
                self.match_question([Some(z), None])? == result
                    && self.match_question([None, Some(a)])? == result,
                "inconsistent bilingual question",
            )?;
        }
        Ok(result)
    }
    fn start(&self, r: &Request) -> R<Session<'_>> {
        let inputs: Vec<_> = r
            .params
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        self.p
            .start("numbers", &self.cases[r.case].solutions, &inputs)
    }
    fn plan<'a>(&self, ex: &'a Exercise) -> Option<&'a prefix::Plan> {
        if !self.specialize {
            return None;
        }
        ex.prefix
            .get_or_init(|| {
                let b = self.p.bundle();
                let algebra = self
                    .algebra
                    .get_or_init(|| domain::Algebra::link(&b.catalog).map(std::rc::Rc::new));
                prefix::Plan::link(b, ex, algebra.clone()?)
            })
            .as_ref()
    }
    /// Spend one full original random path per attempt. Materialize only surviving paths.
    /// The type boundary of the existing numeric law solver is positive integers.
    /// An exhausted budget, ambiguous template or solver error never counts as evidence.
    pub fn construct(&self, id: &str, seed: u64, cap: usize) -> R<Draw<'_>> {
        let e = self.p.bundle().engine()?;
        let case = self
            .ids()
            .position(|k| k == id)
            .ok_or_else(|| invalid("unknown exercise"))?;
        let ex = &self.cases[case];
        let mut rng = PyRandom::new(seed);
        let plan = self.plan(ex);
        let (mut entered, mut prefix_cuts, mut skipped_slots) = (0, 0, 0);
        for attempts in 1..=cap {
            let (pair, trace) = if let Some(plan) = plan {
                match plan.probe(&mut rng) {
                    Ok(trace) => (e.render(ex.question, &trace), trace),
                    Err(skipped) => {
                        prefix_cuts += 1;
                        skipped_slots += skipped;
                        continue;
                    }
                }
            } else {
                e.traced(ex.question, &mut rng)
            };
            let params = bindings(e, ex.question, &trace)?;
            if !ex.typed(&params) {
                continue;
            }
            let request = Request { case, params };
            let mut session = self.start(&request)?;
            entered += 1;
            loop {
                let done = session.advance(1)?;
                let n = session.relation("results")?.rows.len();
                if ex.single && n > 1 {
                    break;
                }
                if n == 1 && (!ex.single || done) {
                    return Ok(Draw {
                        attempts,
                        entered,
                        prefix_cuts,
                        skipped_slots,
                        pair,
                        request,
                        session,
                    });
                }
                if done {
                    break;
                }
            }
        }
        Err(invalid(format!(
            "sampling budget exhausted after {cap} attempts"
        )))
    }
    pub fn finish(&self, r: &Request, s: Session<'_>) -> R<Answer> {
        let result = s.finish()?;
        self.validate(r, &result.table)?;
        Ok(result)
    }
    pub fn solve(&self, r: &Request) -> R<Answer> {
        self.finish(r, self.start(r)?)
    }
    fn validate(&self, r: &Request, t: &Table) -> R<()> {
        let ex = &self.cases[r.case];
        ensure(!t.rows.is_empty(), "no solution in this exercise domain")?;
        ensure(!ex.single || t.rows.len() == 1, "expected one solution")?;
        ensure(
            t.keys.iter().map(|(_, k)| k).eq(ex.outputs.iter()),
            "unexpected result shape",
        )?;
        ensure(
            t.rows.iter().collect::<BTreeSet<_>>().len() == t.rows.len(),
            "duplicate solution",
        )
    }
    pub fn answer(&self, r: &Request, t: &Table) -> R<Pair> {
        self.validate(r, t)?;
        let ex = &self.cases[r.case];
        let mut output = [String::new(), String::new()];
        for (i, row) in t.rows.iter().enumerate() {
            let pair = ex.format.expand::<io::Error>(|_, k| {
                let v = r
                    .params
                    .get(k)
                    .or_else(|| ex.outputs.iter().position(|x| x == k).map(|j| &row[j]))
                    .ok_or_else(|| invalid("unbound answer slot"))?;
                Ok([v.clone(), v.clone()])
            })?;
            for j in 0..2 {
                if i > 0 {
                    output[j].push('\n')
                }
                output[j].push_str(&pair[j]);
            }
        }
        Ok(output)
    }
    /// Parse every submitted line into a complete row. Question inputs must also agree.
    /// Reordering whole rows is permitted. Repetition, loss and extra rows are not.
    pub fn claims(&self, r: &Request, answer: Input<'_>) -> R<Option<BTreeSet<Vec<String>>>> {
        let e = self.p.bundle().engine()?;
        let ex = &self.cases[r.case];
        let lines = answer.map(|a| a.map(|s| s.lines().collect::<Vec<_>>()));
        let n = lines.iter().flatten().next().map_or(0, Vec::len);
        if n == 0 || lines.iter().flatten().any(|v| v.len() != n) || (ex.single && n != 1) {
            return Ok(None);
        }
        let mut claims = BTreeSet::new();
        for k in 0..n {
            let line = lines.each_ref().map(|v| v.as_ref().map(|s| s[k]));
            let Some(path) = unique(e, ex.reply, line)? else {
                return Ok(None);
            };
            if let [Some(z), Some(a)] = line {
                for alt in [[Some(z), None], [None, Some(a)]] {
                    if unique(e, ex.reply, alt)?.as_ref() != Some(&path) {
                        return Ok(None);
                    }
                }
            }
            let mut slots = bindings(e, ex.reply, &path)?;
            for (key, val) in &r.params {
                if slots.remove(key).as_ref() != Some(val) {
                    return Ok(None);
                }
            }
            let row = ex
                .outputs
                .iter()
                .map(|k| slots.remove(k))
                .collect::<Option<Vec<_>>>();
            let Some(row) = row else { return Ok(None) };
            if !slots.is_empty() || !claims.insert(row) {
                return Ok(None);
            }
        }
        Ok(Some(claims))
    }
    /// A fresh evaluation, given only question and answer text. Never trust the generation trace.
    pub fn verify(&self, q: Input<'_>, a: Input<'_>) -> R<bool> {
        let r = self.parse(q)?;
        let Some(claims) = self.claims(&r, a)? else {
            return Ok(false);
        };
        if !self.cases[r.case].typed(&r.params) {
            return Ok(false);
        }
        let t = self.start(&r)?.finish()?.table;
        Ok(!t.rows.is_empty()
            && t.rows.len() == claims.len()
            && t.rows.into_iter().collect::<BTreeSet<_>>() == claims)
    }
}
impl Suite {
    pub fn raw(&self, id: &str, rng: &mut PyRandom) -> R<Pair> {
        let case = self
            .cases
            .iter()
            .find(|x| x.id == id)
            .ok_or_else(|| invalid("unknown exercise"))?;
        Ok(self.p.bundle().engine()?.traced(case.question, rng).0)
    }
}

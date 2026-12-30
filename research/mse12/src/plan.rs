//! Link state and action references once. No spelling of a transition
//! relation (or of a user query) is part of the dispatcher.
use super::*;

pub(super) enum Effect {
    Read,
    Advance,
    Remaining,
    Bound,
    Emit,
    Last,
    Test(bool),
    Bounds(Box<(Bound, Bound, i64)>),
    Step(String),
    Compute(Box<Action>),
}
pub(super) struct Edge(pub Effect, pub String, pub String);
// The seed header names registers. The next header names columns
// in a solved row, in register order.
pub(super) struct Recurrence {
    pub seed: Row,
    pub law: String,
    pub carry: Vec<(String, String)>,
}
pub(super) struct Machine {
    pub state: Option<Recurrence>,
    graph: Vec<(String, Edge)>,
    pub sources: Vec<String>,
    pub item: Option<(String, String)>,
    pub output: Option<String>,
}
// A kind is scoped to its source package. The reading name itself is
// resolved in the package that owns the declaration, including after import.
pub(super) fn reading<'a>(b: &'a Bundle, id: &str) -> R<Option<&'a str>> {
    let c = &b.catalog;
    let f = c.get(id)?;
    let Ok(registry) = c.resolve(&f.space, "readings") else {
        return Ok(None);
    };
    let decl = c.get(registry)?;
    if decl.kind != "schemeta" {
        return Ok(None);
    }
    let names = decl.data.select(&[("kind", &f.kind)], "reading")?;
    let name = match names.as_slice() {
        [] => return Ok(None),
        [name] => *name,
        _ => return Err(bad(format!("duplicate reading for {id}"))),
    };
    require_facts(b, registry)?;
    let program = c
        .resolve(&decl.space, name)
        .map_err(|_| bad(format!("unknown reading {name}")))?;
    Ok(Some(program))
}

impl Machine {
    pub fn edge(&self, s: &str) -> R<&Edge> {
        self.graph
            .iter()
            .find_map(|(k, edge)| (k == s).then_some(edge))
            .ok_or_else(|| bad(format!("unknown state {s}")))
    }

    pub fn link(b: &Bundle, id: &str, views: &BTreeMap<String, View>) -> R<Self> {
        let c = &b.catalog;
        let f = c.get(id)?;
        let desc = &f.data;
        let path = |s: &str| c.resolve(&f.space, s);
        let facts = |id: &str| {
            require_facts(b, id)?;
            c.get(id)
        };
        let config = [("kind", f.kind.as_str())];
        let program = reading(b, id)?.ok_or_else(|| bad(format!("missing reading for {id}")))?;
        let transition = facts(program)?;
        if transition.kind != "relation" {
            return Err(bad("expected transition relation"));
        }
        let g = &transition.data;
        let names = g.column("from")?;
        let terminal = |s: &str| matches!(s, "done" | "cut" | "fail");
        let jump = |s: &str| {
            if terminal(s) || names.contains(&s) {
                Ok(s.to_owned())
            } else {
                Err(bad(format!("unknown state {s} in {program}")))
            }
        };
        jump("start")?;
        let mut m = Self {
            graph: Vec::with_capacity(names.len()),
            state: None,
            sources: vec![],
            item: None,
            output: None,
        };
        let has = |k: &str| desc.keys.iter().any(|(_, role)| role == k);
        for k in ["member", "result"] {
            if has(k) {
                m.output = Some(slot(field(desc, k)?)?.1)
            }
        }
        if has("item") {
            m.item = Some(slot(field(desc, "item")?)?)
        }
        let settings = || facts(path("folds")?);
        for state in names.iter().copied() {
            if terminal(state) {
                return Err(bad("terminal state has outgoing edge"));
            }
            let col = |role: &str| g.one(&[("from", state)], role);
            let action = col("action")?;
            let effect = match action {
                "read" => {
                    m.sources = if has("steps") {
                        if has("part") || has("source") {
                            return Err(bad("ambiguous plan source"));
                        }
                        let steps = path(field(desc, "steps")?)?;
                        let source = facts(steps)?;
                        let t = &source.data;
                        let v = views
                            .get(steps)
                            .ok_or_else(|| bad("expected structured steps"))?;
                        let parts = t.column("part")?;
                        (0..v.len(t))
                            .map(|at| {
                                let i = v
                                    .index(t, at, |_| None)
                                    .ok_or_else(|| bad("invalid step index"))?;
                                c.resolve(&source.space, parts[i]).map(str::to_owned)
                            })
                            .collect::<R<_>>()?
                    } else {
                        desc.column(if has("part") { "part" } else { "source" })?
                            .into_iter()
                            .map(|s| path(s).map(str::to_owned))
                            .collect::<R<_>>()?
                    };
                    if m.sources.is_empty() || m.sources.len() > 48 {
                        return Err(bad("empty or excessive dependencies"));
                    }
                    Effect::Read
                }
                "advance" => {
                    let seed = facts(path(field(desc, "seed")?)?)?;
                    let law = path(field(desc, "step")?)?;
                    let next = header(field(desc, "next")?)?;
                    let t = &seed.data;
                    if seed.kind != "relation"
                        || t.rows.len() != 1
                        || t.keys.len() != next.len()
                        || c.get(law)?.kind != "law"
                        || m.output.is_some()
                    {
                        return Err(bad("invalid scan declaration"));
                    }
                    let mut initial = Row::new();
                    let mut carry = vec![];
                    for (((ty, key), v), (kind, from)) in t.keys.iter().zip(&t.rows[0]).zip(next) {
                        if *ty != kind {
                            return Err(bad("wrong carry type"));
                        }
                        positive(v)?;
                        initial.insert(key.clone(), v.clone());
                        carry.push((key.clone(), from));
                    }
                    m.state = Some(Recurrence {
                        seed: initial,
                        law: law.into(),
                        carry,
                    });
                    Effect::Advance
                }
                "remaining" => Effect::Remaining,
                "bound" => Effect::Bound,
                "emit" => Effect::Emit,
                "last" => Effect::Last,
                "bounds" => {
                    let stride = integer(field(desc, "stride")?)?;
                    if !matches!(stride, -1 | 1) {
                        return Err(bad("uncertified interval stride"));
                    }
                    Effect::Bounds(Box::new((
                        expr(field(desc, "first")?)?,
                        expr(field(desc, "last")?)?,
                        stride,
                    )))
                }
                "step" => {
                    let law = path(field(desc, "step")?)?;
                    if c.get(law)?.kind != "law" {
                        return Err(bad("expected deterministic step"));
                    }
                    Effect::Step(law.into())
                }
                "stop" => Effect::Test(
                    settings()?
                        .data
                        .one(&config, "stop")?
                        .parse()
                        .map_err(bad)?,
                ),
                key => {
                    let a = settings()?;
                    let target = c.resolve(&a.space, a.data.one(&config, key)?)?;
                    let def = c.get(target)?;
                    let transition = match def.kind.as_str() {
                        "law" => Action::Law(target.into()),
                        "relation" => {
                            let t = &facts(target)?.data;
                            if t.rows.is_empty() {
                                Action::Empty
                            } else {
                                Action::Template(expr(field(t, "next")?)?)
                            }
                        }
                        _ => return Err(bad(format!("invalid transition {target}"))),
                    };
                    Effect::Compute(Box::new(transition))
                }
            };
            m.graph.push((
                state.into(),
                Edge(effect, jump(col("yes")?)?, jump(col("no")?)?),
            ));
        }
        Ok(m)
    }
}

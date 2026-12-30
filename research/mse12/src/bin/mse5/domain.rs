//! Numeric rows for ordinary WD1 relations. The same linked rules run over
//! exported tables and the small, unboxed rows used during a random draw.
use super::*;
use ontog_wd1::Catalog;

// A compiled row binds one new value. Inputs precede outputs, so even a
// malformed relation cannot introduce a loop or overwrite a binding.
type Scalar = fn(i64, i64) -> Option<i64>;
struct Rule {
    code: Vec<(Scalar, usize, usize)>,
    outputs: [usize; 4],
}

fn euclid(x: i64, y: i64) -> Option<(i64, i64)> {
    let (mut a, mut b) = (i128::from(x), i128::from(y));
    let (mut u, mut v) = (1i128, 0i128);
    while b != 0 {
        (a, b, u, v) = (b, a % b, v, u - a / b * v);
    }
    Some((a.abs().try_into().ok()?, (u * a.signum()).try_into().ok()?))
}

fn data<'a>(c: &'a Catalog, name: &str) -> Option<&'a Table> {
    let f = c.get(c.resolve("domains", name).ok()?).ok()?;
    (f.space == "domains").then_some(&f.data)
}

impl Rule {
    fn link(c: &Catalog, args: [&str; 3], names: &[&str]) -> Option<Self> {
        let mut slots = vec!["lower", "upper", "step", "zero", "one"];
        slots.extend(args);
        let mut code = Vec::new();
        for name in names {
            let t = data(c, name)?;
            let ix = |s| t.keys.iter().position(|(_, k)| k == s);
            let (l, o, r, b) = (ix("left")?, ix("using")?, ix("right")?, ix("bind")?);
            for row in &t.rows {
                let op: Scalar = match row[o].as_str() {
                    "plus" => i64::checked_add,
                    "minus" => i64::checked_sub,
                    "times" => i64::checked_mul,
                    "divide" => i64::checked_div,
                    "modulo" => i64::checked_rem_euclid,
                    "minimum" => |x, y| Some(x.min(y)),
                    "maximum" => |x, y| Some(x.max(y)),
                    "coefficient" => |x, y| Some(euclid(x, y)?.1),
                    "gcd" => |x, y| Some(euclid(x, y)?.0),
                    "equals" => |x, y| Some(i64::from(x == y)),
                    "at-most" => |x, y| Some(i64::from(x <= y)),
                    "less" => |x, y| Some(i64::from(x < y)),
                    "and" => |x, y| Some(i64::from(x != 0 && y != 0)),
                    _ => return None,
                };
                let at = |name| slots.iter().position(|&s| s == name);
                if at(&row[b]).is_some() || slots.len() >= 32 {
                    return None;
                }
                code.push((op, at(&row[l])?, at(&row[r])?));
                slots.push(row[b].as_str());
            }
        }
        let at = |name| slots.iter().position(|&s| s == name);
        let ok = at(if names.len() > 1 { "compatible" } else { "one" })?;
        Some(Self {
            code,
            outputs: [at("first")?, at("last")?, at("stride")?, ok],
        })
    }

    // None means an arithmetic error, distinct from a proven empty relation.
    fn apply(&self, a: Span, b: [i64; 3]) -> Option<Span> {
        let mut v = [0; 32];
        v[..8].copy_from_slice(&[a.lo, a.hi, a.step, 0, 1, b[0], b[1], b[2]]);
        for (i, &(f, x, y)) in self.code.iter().enumerate() {
            v[i + 8] = f(v[x], v[y])?;
        }
        let [lo, hi, step, ok] = self.outputs.map(|i| v[i]);
        Some(if ok == 0 {
            Span::EMPTY
        } else {
            Span { lo, hi, step }
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Span {
    pub lo: i64,
    pub hi: i64,
    pub step: i64,
}
impl Span {
    const EMPTY: Self = Self {
        lo: 1,
        hi: 0,
        step: 1,
    };
    fn empty(self) -> bool {
        self.lo > self.hi
    }
    fn values(self) -> [i64; 3] {
        [self.lo, self.hi, self.step]
    }
}

struct Reading {
    anchored: bool,
    unit: bool,
    project: Rule,
    intersect: Rule,
}
impl Reading {
    fn unit(c: &Catalog, kind: &str) -> Option<bool> {
        match data(c, "kinds.schemeta")?
            .one(&[("kind", kind)], "stride")
            .ok()?
        {
            "unit" => Some(true),
            "step" => Some(false),
            _ => None,
        }
    }
    fn link(c: &Catalog, kind: &str) -> Option<Self> {
        let t = data(c, "kinds.schemeta")?;
        let get = |k| t.one(&[("kind", kind)], k).ok();
        Some(Self {
            anchored: match get("anchor")? {
                "relative" => true,
                "zero" => false,
                _ => return None,
            },
            unit: Self::unit(c, kind)?,
            project: Rule::link(c, ["origin", "unused", "reserved"], &[get("project")?])?,
            intersect: Rule::link(
                c,
                ["start", "end", "pitch"],
                &[get("intersect")?, get("compatible")?],
            )?,
        })
    }
    fn meet(&self, a: Span, b: Span) -> Option<Span> {
        if a.empty() || b.empty() {
            return Some(Span::EMPTY);
        }
        self.intersect.apply(a, b.values())
    }
}

pub(super) struct Algebra {
    extend: Rule,
    rows: Reading,
    prefix: Reading,
    exact_unit: bool,
}
impl Algebra {
    pub fn link(c: &Catalog) -> Option<Self> {
        let t = data(c, "lifting.schemeta")?;
        let get = |k| t.one(&[], k).ok();
        Some(Self {
            extend: Rule::link(c, ["change", "distance", "reserved"], &[get("accumulate")?])?,
            rows: Reading::link(c, "domain")?,
            prefix: Reading::link(c, get("relaxed")?)?,
            exact_unit: Reading::unit(c, get("exact")?)?,
        })
    }
    pub fn lift(
        &self,
        base: i64,
        deltas: impl Iterator<Item = Option<(i64, i64)>>,
        exact: bool,
    ) -> Option<Span> {
        let mut s = Span {
            lo: base,
            hi: base,
            step: 0,
        };
        for pair in deltas {
            let (d, n) = pair?;
            s = self.extend.apply(s, [d, n, 0])?;
        }
        if s.lo < -1_000_000 || s.hi > 1_000_000 {
            return None;
        }
        let unit = if exact {
            self.exact_unit
        } else {
            self.prefix.unit
        };
        if unit || s.step == 0 {
            s.step = 1;
        }
        Some(s)
    }
    pub fn projected(&self, rows: &[(bool, Span)], anchor: i64) -> Option<Span> {
        let mut value = None;
        for &(relative, span) in rows {
            let next = if relative {
                self.rows.project.apply(span, [anchor, 0, 0])?
            } else {
                span
            };
            value = Some(match value {
                Some(v) => self.rows.meet(v, next)?,
                None => next,
            });
        }
        value
    }
    pub fn possible(&self, s: Span, lo: i64, hi: i64) -> bool {
        // Unknown never justifies rejecting a candidate.
        self.prefix
            .meet(s, Span { lo, hi, step: 1 })
            .is_none_or(|v| !v.empty())
    }
}

impl prefix::Plan {
    pub(super) fn table(&self, c: &Catalog) -> Option<Table> {
        let mut out = data(c, "empty.domain")?.clone();
        for (name, terms) in self.roles.iter().zip(&self.tests) {
            if name == "zero" || terms.is_empty() {
                return None;
            }
            for &(relative, span) in terms {
                let anchor = if relative { &self.roles[0] } else { "zero" };
                let mut row = vec![name.clone(), anchor.to_owned()];
                row.extend(span.values().map(|n| n.to_string()));
                out.rows.push(row);
            }
        }
        Some(out)
    }
}

#[path = "domain_io.rs"]
mod domain_io;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_finite_intersections_match_plain_sets() -> R<()> {
        let suite = Suite::load(".")?;
        let c = &suite.p.bundle().catalog;
        let meet = Reading::link(c, "progression").unwrap();
        let clip = Reading::link(c, "interval").unwrap();
        let mut spans = Vec::new();
        for lo in -8..=8 {
            for step in 1..=6 {
                for hi in (lo..=8).step_by(step as usize) {
                    spans.push(Span { lo, hi, step });
                }
            }
        }
        let contains = |r: Span, n: i64| r.lo <= n && n <= r.hi && (n - r.lo) % r.step == 0;
        for &x in &spans {
            for &y in &spans {
                let result = meet.meet(x, y).unwrap();
                for n in -9..=9 {
                    assert_eq!(
                        contains(result, n),
                        contains(x, n) && contains(y, n),
                        "{x:?} {y:?} {result:?} {n}"
                    );
                }
                if y.step == 1 {
                    assert_eq!(clip.meet(x, y), Some(result));
                }
            }
        }
        let huge = Span {
            lo: 1,
            hi: 1,
            step: i64::MAX,
        };
        let even = Span {
            lo: 0,
            hi: 10,
            step: 2,
        };
        assert!(
            meet.meet(huge, even).is_none(),
            "overflow is not proof of emptiness"
        );
        assert_eq!(meet.meet(Span::EMPTY, even), Some(Span::EMPTY));
        println!(
            "Checked {} ordered pairs of bounded progressions.",
            spans.len().pow(2)
        );
        Ok(())
    }

    #[test]
    fn shared_arithmetic_is_lazy_and_rejects_unknown_bindings() -> R<()> {
        let s = Suite::load(".")?;
        assert!(s.algebra.get().is_none());
        let mut cases = s.cases.iter();
        s.plan(cases.next().unwrap()).unwrap();
        let first = s.algebra.get().unwrap().as_ref().unwrap();
        assert_eq!(std::rc::Rc::strong_count(first), 2);
        s.plan(cases.next().unwrap()).unwrap();
        assert_eq!(std::rc::Rc::strong_count(first), 3);
        assert!(cases.all(|e| e.prefix.get().is_none()));
        let b = &s.p.bundle().catalog;
        assert!(Rule::link(b, ["origin", "unused", "reserved"], &["nonempty"]).is_none());
        assert!(Rule::link(
            b,
            ["origin", "unused", "reserved"],
            &["translate", "translate"]
        )
        .is_none());
        assert!(Reading::link(b, "nothing").is_none());
        Ok(())
    }
}

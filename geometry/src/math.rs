//! Small, typed, positive-integer propagation plus Euclidean primitives.
//! The symbolic patterns, their surface language and all instances live outside Rust.
use crate::Result;
use std::collections::BTreeMap;
pub type Numbers = BTreeMap<String, i64>;
pub type Points = BTreeMap<String, [f64; 2]>;
pub struct Op {
    pub name: String,
    pub args: Vec<String>,
}
impl Op {
    pub fn new(name: &str, args: Vec<String>) -> Result<Self> {
        let sig = match name {
            "product" | "sum" | "range" => "nnn",
            "square" => "nn",
            "ratio" => "nnnn",
            "xy" => "pnn",
            "move" => "ppnn",
            "mid" | "perp" | "equidistant" => "ppp",
            "center" | "parallel" => "pppp",
            "cross" => "ppppp",
            "dist" => "ppn",
            "fit" | "fitbox" => "ppppnnn",
            _ => return Err(format!("unknown operation {name}").into()),
        };
        if args.len() != sig.len() {
            return Err(format!("bad arity for {name}").into());
        }
        for (ty, v) in sig.chars().zip(&args) {
            if !(v.starts_with(&format!("{ty}:")) || ty == 'n' && v.parse::<i64>().is_ok()) {
                return Err(format!("expected {ty}, got {v} in {name}").into());
            }
        }
        Ok(Self {
            name: name.into(),
            args,
        })
    }
    pub fn numeric(&self) -> bool {
        matches!(
            self.name.as_str(),
            "product" | "sum" | "range" | "square" | "ratio"
        )
    }
}
fn num(k: &str, n: &Numbers) -> Option<i64> {
    if let Some(x) = k.strip_prefix("n:") {
        n.get(x).copied()
    } else {
        k.parse().ok()
    }
}
fn put(k: &str, v: i64, n: &mut Numbers) -> Option<()> {
    if let Some(w) = num(k, n) {
        return (v == w).then_some(());
    }
    if v <= 0 {
        return None;
    }
    n.insert(k.strip_prefix("n:")?.to_string(), v);
    Some(())
}
// true = discharged. false = still needs a binding. None = inconsistent.
fn propagate(op: &Op, n: &mut Numbers) -> Option<bool> {
    let a = &op.args;
    let get = |i: usize| num(&a[i], n);
    let (l, r) = (get(0), get(1));
    match op.name.as_str() {
        "range" => {
            if let (Some(lo), Some(x), Some(hi)) = (l, r, get(2)) {
                (lo <= x && x <= hi).then_some(true)
            } else {
                Some(false)
            }
        }
        "ratio" => {
            if let (Some(lo), Some(x), Some(y), Some(hi)) = (l, r, get(2), get(3)) {
                let x = i128::from(x) * 100;
                let y = i128::from(y);
                (y > 0 && i128::from(lo) * y <= x && x <= i128::from(hi) * y).then_some(true)
            } else {
                Some(false)
            }
        }
        "square" => match (l, r) {
            (Some(x), _) => {
                put(&a[1], x.checked_mul(x)?, n)?;
                Some(true)
            }
            (_, Some(y)) => {
                let x = y.checked_isqrt()?;
                if x * x != y {
                    return None;
                };
                put(&a[0], x, n)?;
                Some(true)
            }
            _ => Some(false),
        },
        "product" | "sum" => {
            let prod = op.name == "product";
            let inv = |z: i64, t: i64| {
                if prod {
                    if z.checked_rem(t)? != 0 {
                        None
                    } else {
                        z.checked_div(t)
                    }
                } else {
                    z.checked_sub(t)
                }
            };
            match (l, r, get(2)) {
                (Some(x), Some(y), _) => put(
                    &a[2],
                    if prod {
                        x.checked_mul(y)?
                    } else {
                        x.checked_add(y)?
                    },
                    n,
                )?,
                (Some(x), None, Some(z)) => put(&a[1], inv(z, x)?, n)?,
                (None, Some(y), Some(z)) => put(&a[0], inv(z, y)?, n)?,
                _ => return Some(false),
            }
            Some(true)
        }
        _ => None,
    }
}
pub fn solve(rules: &[Op], n: &mut Numbers) -> Result<bool> {
    let mut pending: Vec<_> = rules.iter().filter(|r| r.numeric()).collect();
    loop {
        let size = pending.len();
        let mut bad = false;
        pending.retain(|op| match propagate(op, n) {
            Some(pass) => !pass,
            None => {
                bad = true;
                false
            }
        });
        if bad {
            return Ok(false);
        }
        if pending.is_empty() {
            return Ok(true);
        }
        if size == pending.len() {
            return Err(format!(
                "underdetermined constraint: {} {:?}",
                pending[0].name, pending[0].args
            )
            .into());
        }
    }
}
type Pt = [f64; 2];
fn minus(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}
fn add(a: Pt, b: Pt) -> Pt {
    [a[0] + b[0], a[1] + b[1]]
}
fn mul(a: Pt, k: f64) -> Pt {
    [a[0] * k, a[1] * k]
}
fn dot(a: Pt, b: Pt) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn det(a: Pt, b: Pt) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn len(a: Pt) -> f64 {
    a[0].hypot(a[1])
}
fn mid(a: Pt, b: Pt) -> Pt {
    mul(add(a, b), 0.5)
}
fn dist(a: Pt, b: Pt) -> f64 {
    len(minus(a, b))
}
fn eq(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-8 * (1. + a.abs().max(b.abs()))
}
fn circumcenter(a: Pt, b: Pt, c: Pt) -> Result<Pt> {
    let u = minus(b, a);
    let v = minus(c, a);
    let d = 2. * det(u, v);
    if eq(d, 0.) {
        return Err("no unique circumcenter".into());
    }
    Ok(add(
        a,
        mul(
            [
                dot(u, u) * v[1] - dot(v, v) * u[1],
                dot(v, v) * u[0] - dot(u, u) * v[0],
            ],
            1. / d,
        ),
    ))
}
fn upper(o: Pt, a: Pt, q: Pt, b: Pt) -> Result<Pt> {
    let (r, s, d) = (dist(o, a), dist(q, b), dist(o, q));
    if d <= 0. || r <= 0. || s <= 0. {
        return Err("degenerate circles".into());
    }
    let x = (r * r - s * s + d * d) / (2. * d);
    let h2 = r * r - x * x;
    if h2 <= 1e-10 {
        return Err("two distinct intersections required".into());
    }
    let u = mul(minus(q, o), 1. / d);
    let m = add(o, mul(u, x));
    let v = mul([-u[1], u[0]], h2.sqrt());
    if eq(v[1], 0.) {
        return Err("upper branch ambiguous".into());
    }
    Ok(if v[1] > 0. { minus(m, v) } else { add(m, v) })
}
pub fn construct(ops: &[Op], n: &Numbers) -> Result<Points> {
    let mut pts = Points::new();
    let mut map = None;
    for op in ops.iter().filter(|o| !o.numeric()) {
        let a = &op.args;
        let p = |i: usize| -> Result<Pt> {
            pts.get(&a[i][2..])
                .copied()
                .ok_or_else(|| format!("unconstructed point {}", a[i]).into())
        };
        let f = |i: usize| -> Result<f64> {
            num(&a[i], n)
                .map(|x| x as f64)
                .ok_or_else(|| format!("unknown number {}", a[i]).into())
        };
        let ensure = |b: bool| -> Result<()> {
            if b {
                Ok(())
            } else {
                Err(format!("failed geometric condition {} {:?}", op.name, a).into())
            }
        };
        let pt = match op.name.as_str() {
            "xy" => [f(1)?, f(2)?],
            "move" => {
                let (s, c) = f(3)?.to_radians().sin_cos();
                add(p(1)?, mul([c, s], f(2)?))
            }
            "mid" => mid(p(1)?, p(2)?),
            "center" => circumcenter(p(1)?, p(2)?, p(3)?)?,
            "cross" => upper(p(1)?, p(2)?, p(3)?, p(4)?)?,
            "dist" => {
                ensure(eq(dist(p(0)?, p(1)?), f(2)?))?;
                continue;
            }
            "equidistant" => {
                ensure(eq(dist(p(0)?, p(1)?), dist(p(0)?, p(2)?)))?;
                continue;
            }
            "perp" | "parallel" => {
                let u = minus(p(0)?, p(1)?);
                let v = minus(p(2)?, if a.len() == 3 { p(1)? } else { p(3)? });
                let test = if a.len() == 3 { dot(u, v) } else { det(u, v) };
                ensure(len(u) * len(v) > 1e-10 && test.abs() < 1e-8 * len(u) * len(v))?;
                continue;
            }
            "fit" | "fitbox" => {
                let mut from = mid(p(0)?, p(1)?);
                let base = if op.name == "fitbox" {
                    from[1] = mid(p(2)?, p(3)?)[1];
                    dist(p(0)?, p(1)?)
                } else {
                    dist(p(2)?, p(3)?)
                };
                ensure(map.is_none() && base > 1e-10 && f(6)? > 0.)?;
                map = Some((from, [f(4)?, f(5)?], f(6)? / base));
                continue;
            }
            _ => return Err("unexpected operator".into()),
        };
        if pt.iter().any(|x| !x.is_finite()) || pts.insert(a[0][2..].to_string(), pt).is_some() {
            return Err(format!("duplicate or invalid point {}", a[0]).into());
        }
    }
    if let Some((from, to, scale)) = map {
        for xy in pts.values_mut() {
            *xy = add(to, mul(minus(*xy, from), scale))
        }
    }
    Ok(pts)
}

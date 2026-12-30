//! Numeric view projections only. The templates decide which elements, point
//! names, attributes, styles and layers make up a drawing.
use std::collections::BTreeMap;

type Pair = [f64; 2];

fn unit([x, y]: Pair, [u, v]: Pair) -> Result<Pair, String> {
    let d = (u - x).hypot(v - y);
    if !d.is_finite() || d < 1e-9 {
        return Err("direction of zero or invalid vector".into());
    }
    Ok([(u - x) / d, (v - y) / d])
}

fn shift([x, y]: Pair, [u, v]: Pair, k: f64) -> Pair {
    [x + k * u, y + k * v]
}

fn xy([x, y]: Pair) -> String {
    format!("{x:.6} {y:.6}")
}

/// Points have already been mapped into the viewport. A pair or triple
/// of letters names the ordered endpoints of a segment or the rays of an angle.
pub fn project(
    ty: &str,
    name: &str,
    points: &BTreeMap<String, [f64; 2]>,
    nums: &BTreeMap<String, i64>,
    stage: usize,
    last: usize,
) -> Result<String, String> {
    let invalid = || format!("invalid drawing slot {{{ty}:{name}}}");
    let pt = |key: &str| {
        let p = *points
            .get(key)
            .ok_or_else(|| format!("unknown point {key} in {{{ty}:{name}}}"))?;
        if p.iter().all(|x| x.is_finite()) {
            Ok(p)
        } else {
            Err(invalid())
        }
    };
    let scalar = |z: f64| {
        if z.is_finite() {
            Ok(format!("{z:.6}"))
        } else {
            Err(invalid())
        }
    };
    let point_letters =
        |s: &str| -> Result<Vec<Pair>, String> { s.chars().map(|c| pt(&c.to_string())).collect() };
    let with_size = || -> Result<(Vec<Pair>, f64), String> {
        let (ids, k) = name.split_once('_').ok_or_else(invalid)?;
        let n = k.parse::<i32>().map_err(|_| invalid())?;
        Ok((point_letters(ids)?, f64::from(n)))
    };
    match ty {
        "n" | "answer" => {
            let n = nums
                .get(name)
                .ok_or_else(|| format!("missing number {name}"))?;
            Ok(if ty == "answer" && stage < last {
                "?".into()
            } else {
                n.to_string()
            })
        }
        "p" => Ok(xy(pt(name)?)),
        "cx" => scalar(pt(name)?[0]),
        "cy" => scalar(pt(name)?[1]),
        "len" | "mx" | "my" => {
            let pts = point_letters(name)?;
            let &[[x, y], [u, v]] = pts.as_slice() else {
                return Err(invalid());
            };
            scalar(match ty {
                "len" => (u - x).hypot(v - y),
                "mx" => (x + u) * 0.5,
                _ => (y + v) * 0.5,
            })
        }
        "nx" | "ny" | "ox" | "oy" => {
            let (pts, d) = with_size()?;
            let &[a, b] = pts.as_slice() else {
                return Err(invalid());
            };
            let [dx, dy] = unit(a, b)?;
            let q = if ty.starts_with('n') {
                let mid = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
                shift(mid, [dy, -dx], d)
            } else {
                shift(b, [dx, dy], d)
            };
            scalar(q[usize::from(ty.ends_with('y'))])
        }
        "right" | "arc" => {
            let (pts, d) = with_size()?;
            let &[a, o, b] = pts.as_slice() else {
                return Err(invalid());
            };
            if d <= 0. {
                return Err(invalid());
            }
            let u = unit(o, a)?;
            let v = unit(o, b)?;
            let cross = u[0] * v[1] - u[1] * v[0];
            let start = shift(o, u, d);
            let end = shift(o, v, d);
            let first = xy(start);
            let last = xy(end);
            if ty == "right" {
                if (u[0] * v[0] + u[1] * v[1]).abs() > 1e-7 {
                    return Err(format!("not a right angle: {name}"));
                }
                let mid = xy(shift(start, v, d));
                Ok(format!("M{first} L{mid} {last}"))
            } else {
                if cross.abs() < 1e-10 {
                    return Err(format!("degenerate arc: {name}"));
                }
                let sweep = u8::from(cross > 0.);
                Ok(format!("M{first} A{d} {d} 0 0 {sweep} {last}"))
            }
        }
        _ => Err(invalid()),
    }
}

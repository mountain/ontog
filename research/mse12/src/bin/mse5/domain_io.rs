//! Standalone operations keep the WD1 header, including on an empty result.
//! Imported constraints are explicit query inputs only. Sampling derives its
//! own rows from the mandatory guard.
use super::*;

const PROGRESSION: &str = "{integer:lower}｜{integer:upper}｜{integer:step}";
fn checked<T>(v: Option<T>) -> R<T> {
    v.ok_or_else(|| invalid("unknown domain reading, missing bound or arithmetic overflow"))
}
fn number(text: &str) -> R<i64> {
    let x = text.parse::<i64>().map_err(invalid)?;
    ensure(x.to_string() == text, "expected canonical integer")?;
    Ok(x)
}
fn read(c: &Catalog, path: &str) -> R<(Reading, Table)> {
    let kind = checked(Path::new(path).extension().and_then(|x| x.to_str()))?;
    let reading = checked(Reading::link(c, kind))?;
    let t = Table::parse(path, &std::fs::read_to_string(path)?)?;
    let head = if reading.anchored {
        let mut fields = Table::parse("terms.domain", "{role:target}｜{role:relative}")?.keys;
        fields.extend(Table::parse("output.progression", PROGRESSION)?.keys);
        ensure(
            !reading.unit && checked(data(c, "empty.domain"))?.keys == fields,
            "invalid domain header",
        )?;
        fields
    } else {
        let mut h = Table::parse("output.progression", PROGRESSION)?.keys;
        if reading.unit {
            h.pop();
        }
        h
    };
    ensure(t.keys == head, "wrong columns for this domain kind")?;
    Ok((reading, t))
}
fn span(r: &Reading, row: &[String]) -> R<Span> {
    let (lo, hi) = (number(&row[0])?, number(&row[1])?);
    let step = if r.unit { 1 } else { number(&row[2])? };
    ensure(
        step > 0 && lo <= hi && (i128::from(hi) - i128::from(lo)) % i128::from(step) == 0,
        "invalid endpoints or stride",
    )?;
    Ok(Span { lo, hi, step })
}
fn simple(c: &Catalog, path: &str) -> R<(Reading, Span)> {
    let (r, t) = read(c, path)?;
    ensure(
        !r.anchored && t.rows.len() <= 1,
        "expected a single interval or progression",
    )?;
    let s = match t.rows.first() {
        None => Span::EMPTY,
        Some(row) => span(&r, row)?,
    };
    Ok((r, s))
}
fn output(s: Span) -> R<Table> {
    let mut t = Table::parse("output.progression", PROGRESSION)?;
    if !s.empty() {
        let row = s.values().map(|x| x.to_string()).to_vec();
        ensure(
            s.step > 0 && (i128::from(s.hi) - i128::from(s.lo)) % i128::from(s.step) == 0,
            "invalid derived progression",
        )?;
        t.rows.push(row);
    }
    Ok(t)
}

// A domain row constrains the difference target - relative. Bind either
// endpoint, intersect all available constraints and leave other roles open.
fn project(c: &Catalog, path: &str, role: &str, args: &[String]) -> R<Span> {
    let (r, t) = read(c, path)?;
    ensure(r.anchored, "expected a domain")?;
    let mut bindings = BTreeMap::from([("zero", 0)]);
    for arg in args {
        let (k, s) = checked(arg.split_once('='))?;
        ensure(
            k != role && bindings.insert(k, number(s)?).is_none(),
            "conflicting binding",
        )?;
    }
    let reverse = checked(data(c, "lifting.schemeta"))?.one(&[], "reverse")?;
    let reflect = checked(Rule::link(c, ["origin", "unused", "reserved"], &[reverse]))?;
    let mut found = BTreeSet::new();
    let mut value = None;
    let mut viable = true;
    for row in &t.rows {
        let (x, y) = (row[0].as_str(), row[1].as_str());
        ensure(x != "zero" && x != y, "invalid relative constraint")?;
        found.extend([x, y]);
        let s = span(&r, &row[2..])?;
        let next = match (bindings.get(x), bindings.get(y)) {
            (Some(&a), Some(&b)) => {
                let d = checked(a.checked_sub(b))?;
                viable &= !checked(r.meet(
                    s,
                    Span {
                        lo: d,
                        hi: d,
                        step: 1,
                    },
                ))?
                .empty();
                continue;
            }
            (None, Some(&b)) if x == role => checked(r.project.apply(s, [b, 0, 0]))?,
            (Some(&a), None) if y == role => checked(reflect.apply(s, [a, 0, 0]))?,
            _ => continue,
        };
        value = Some(match value {
            None => next,
            Some(v) => checked(r.meet(v, next))?,
        });
    }
    ensure(
        role != "zero"
            && (t.rows.is_empty() || found.contains(role))
            && bindings.keys().all(|k| *k == "zero" || found.contains(k)),
        "unknown binding",
    )?;
    if t.rows.is_empty() || !viable {
        return Ok(Span::EMPTY);
    }
    checked(value)
}

impl Suite {
    pub fn domain_command(&self, args: &[String]) -> R<Table> {
        let c = &self.p.bundle().catalog;
        match args {
            [op, id] if op == "domain" => {
                let ex = checked(self.cases.iter().find(|e| e.id == *id))?;
                checked(checked(self.plan(ex))?.table(c))
            }
            [op, path, role, bindings @ ..] if op == "project" => {
                output(project(c, path, role, bindings)?)
            }
            [op, x, y] if op == "intersect" || op == "compatible" => {
                let (_, a) = simple(c, x)?;
                let (r, b) = simple(c, y)?;
                let s = checked(r.meet(a, b))?;
                if op == "intersect" {
                    return output(s);
                }
                let mut t = Table::parse("answer.relation", "{bool:compatible}")?;
                t.rows.push(vec![(!s.empty()).to_string()]);
                Ok(t)
            }
            _ => Err(invalid("invalid domain command or arguments")),
        }
    }
}

//! Translate two WD1 readings to a single, ordinary OntoG Bound.
use super::*;
use ontog::bound::Bound;

pub(crate) struct Pattern {
    rule: Bound,
    pub slots: Table,
    pub groups: Vec<Vec<String>>,
    raw: bool,
}

pub fn canonical(s: &str) -> String {
    s.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

impl Pattern {
    pub fn compile(
        reading: &str,
        expression: &str,
        sorts: &BTreeSet<String>,
        constants: &BTreeSet<String>,
        vars: &BTreeMap<String, String>,
        mut slots: Table,
    ) -> Result<Self> {
        let raw = match reading {
            "tokens" => true,
            "slots" => false,
            _ => return Err(bad("unknown pattern reading")),
        };
        let mut words = expression.split_ascii_whitespace();
        let head = words
            .next()
            .filter(|s| sorts.contains(*s))
            .ok_or_else(|| bad("expected a declared typecode"))?;
        // A raw typecode can itself be "{slot:v0}". Treat it exactly like
        // other constants. The escapes are outside the ASCII math alphabet.
        let literal = |s: &str| {
            if raw {
                s.replace('{', "\u{e000}").replace('}', "\u{e001}")
            } else {
                s.to_owned()
            }
        };
        let mut source = vec![literal(head)];
        let mut index = BTreeMap::new();
        for word in words {
            if constants.contains(word) {
                source.push(literal(word));
                continue;
            }
            let (ty, v) = if raw {
                (
                    vars.get(word)
                        .ok_or_else(|| bad(format!("unknown symbol {word}")))?
                        .as_str(),
                    word,
                )
            } else {
                word.strip_prefix('{')
                    .and_then(|s| s.strip_suffix('}'))
                    .and_then(|s| s.split_once(':'))
                    .ok_or_else(|| bad(format!("expected a complete typed slot, got {word}")))?
            };
            if vars.get(v).map(String::as_str) != Some(ty) {
                return Err(bad(format!("undeclared or ill-typed slot {v}")));
            }
            let pos = *index.entry(v).or_insert_with(|| {
                slots.rows.push(vec![v.to_owned(), ty.to_owned()]);
                slots.rows.len() - 1
            });
            source.push(if raw {
                format!("{{slot:v{pos}}}")
            } else {
                word.to_owned()
            });
        }
        let text = source.join(" ");
        let rule = Bound::new(&text, &text)?;
        if rule.keys.len() != slots.rows.len()
            || rule
                .keys
                .iter()
                .zip(&slots.rows)
                .enumerate()
                .any(|(i, ((t, k), r))| {
                    if raw {
                        t != "slot" || *k != format!("v{i}")
                    } else {
                        *t != r[1] || *k != r[0]
                    }
                })
        {
            return Err(bad("slot signature differs from the template"));
        }
        Ok(Self {
            rule,
            slots,
            groups: vec![],
            raw,
        })
    }

    pub fn fill(&self, values: &BTreeMap<&str, &str>) -> Result<String> {
        let mut slots = self.slots.rows.iter();
        let [out, _] = self.rule.expand(|_, _| {
            let slot = slots.next().ok_or_else(|| bad("unlinked slot"))?;
            let value = values
                .get(slot[0].as_str())
                .ok_or_else(|| bad("unbound slot"))?;
            Ok::<_, Error>([value.to_string(), value.to_string()])
        })?;
        let text = if self.raw {
            out.replace('\u{e000}', "{").replace('\u{e001}', "}")
        } else {
            out
        };
        Ok(canonical(&text))
    }
}

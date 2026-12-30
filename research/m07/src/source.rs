//! Single-file source cursor. Statement ordinals pin visibility even during
//! a later replay. The original text is borrowed, never rewritten into axioms.
use super::*;
use std::{
    collections::{HashMap, HashSet},
    str::SplitAsciiWhitespace,
};
pub(super) type Sym = u32;
pub(super) type Id = usize;
pub(super) type Pair = (Sym, Sym);
pub(super) fn pair(a: Sym, b: Sym) -> Pair {
    (a.min(b), a.max(b))
}
pub(super) struct Tokens<'a>(SplitAsciiWhitespace<'a>);
impl<'a> Tokens<'a> {
    pub fn new(s: &'a str) -> Self {
        Self(s.split_ascii_whitespace())
    }
    pub fn next(&mut self) -> Result<Option<&'a str>> {
        loop {
            match self.0.next() {
                Some("$(") => loop {
                    let t = self.0.next().ok_or_else(|| bad("unclosed comment"))?;
                    if t == "$)" {
                        break;
                    }
                    if t.contains("$(") || t.contains("$)") {
                        return Err(bad("invalid comment delimiter"));
                    }
                },
                Some("$)" | "$[" | "$]") => {
                    return Err(bad("unexpected comment end or file inclusion"))
                }
                t => return Ok(t),
            }
        }
    }
    fn require(&mut self) -> Result<&'a str> {
        self.next()?.ok_or_else(|| bad("unexpected end of file"))
    }
}
pub(super) struct Rule {
    pub mandatory: Box<[Id]>,
    pub required: Box<[Pair]>,
}
pub(super) struct Statement<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    pub end: Id,
    pub formula: Box<[Sym]>,
    pub rule: Option<Box<Rule>>,
    pub commit: Option<Box<Commit<'a>>>,
}
#[derive(Default)]
pub(super) struct Source<'a> {
    pub labels: HashMap<&'a str, Id>,
    pub statements: Vec<Statement<'a>>,
    pub symbols: Vec<&'a str>,
    pub variables: Vec<bool>,
}
#[derive(Default)]
struct Environment<'a> {
    symbols: HashMap<&'a str, Sym>,
    active: HashSet<Sym>,
    floats: HashSet<Sym>,
    sorts: HashMap<Sym, Sym>,
    vars: Vec<Sym>,
    hyps: Vec<Id>,
    distinct: Vec<Pair>,
    blocks: Vec<(usize, usize, usize)>,
}
impl<'a> Environment<'a> {
    fn symbol(&self, s: &str) -> Result<Sym> {
        self.symbols
            .get(s)
            .copied()
            .ok_or_else(|| bad(format!("unknown symbol {s}")))
    }
    fn declare(&mut self, src: &mut Source<'a>, kind: &str, items: &[&'a str]) -> Result<()> {
        if items.is_empty() {
            return Err(bad("empty declaration"));
        }
        if kind == "$d" {
            let mut group = Vec::new();
            for &item in items {
                let v = self.symbol(item)?;
                if !self.active.contains(&v) || group.contains(&v) {
                    return Err(bad("invalid $d"));
                }
                for &u in &group {
                    self.distinct.push(pair(u, v))
                }
                group.push(v);
            }
            if group.len() < 2 {
                return Err(bad("short $d"));
            }
            return Ok(());
        }
        let variable = kind == "$v";
        if !variable && !self.blocks.is_empty() {
            return Err(bad("local constant"));
        }
        for &word in items {
            if word.contains('$') || src.labels.contains_key(word) {
                return Err(bad("bad symbol"));
            }
            let id = if let Some(&id) = self.symbols.get(word) {
                if !variable || !src.variables[id as usize] {
                    return Err(bad("symbol redeclared"));
                }
                id
            } else {
                let id = Sym::try_from(src.symbols.len()).map_err(bad)?;
                self.symbols.insert(word, id);
                src.symbols.push(word);
                src.variables.push(variable);
                id
            };
            if variable {
                if !self.active.insert(id) {
                    return Err(bad("duplicate variable"));
                }
                self.vars.push(id);
            }
        }
        Ok(())
    }
    fn close(&mut self, src: &mut Source) -> Result<()> {
        let (vars, hyps, dv) = self.blocks.pop().ok_or_else(|| bad("unexpected close"))?;
        for v in self.vars.drain(vars..) {
            self.active.remove(&v);
        }
        let end = src.statements.len();
        for id in self.hyps.drain(hyps..) {
            let s = &mut src.statements[id];
            s.end = end;
            if s.kind == "$f" {
                self.floats.remove(&s.formula[1]);
            }
        }
        self.distinct.truncate(dv);
        Ok(())
    }
    fn statement(
        &mut self,
        src: &mut Source<'a>,
        name: &'a str,
        kind: &'a str,
        body: &[&str],
    ) -> Result<Id> {
        let id = src.statements.len();
        if !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            || self.symbols.contains_key(name)
            || src.labels.insert(name, id).is_some()
        {
            return Err(bad("invalid or duplicate label"));
        }
        let formula = body
            .iter()
            .map(|s| self.symbol(s))
            .collect::<Result<Vec<_>>>()?;
        if formula.is_empty() || src.variables[formula[0] as usize] {
            return Err(bad("missing typecode"));
        }
        if kind == "$f" {
            if formula.len() != 2
                || !self.active.contains(&formula[1])
                || !self.floats.insert(formula[1])
                || self
                    .sorts
                    .insert(formula[1], formula[0])
                    .is_some_and(|old| old != formula[0])
            {
                return Err(bad("invalid floating declaration"));
            }
        } else if formula
            .iter()
            .any(|&v| src.variables[v as usize] && !self.floats.contains(&v))
        {
            return Err(bad("inactive or untyped variable"));
        }
        let rule = if matches!(kind, "$a" | "$p") {
            // Mandatory hypotheses retain declaration order, including interleaved $f and $e.
            let mut vars = HashSet::new();
            let mut include =
                |f: &[Sym]| vars.extend(f.iter().copied().filter(|&v| src.variables[v as usize]));
            include(&formula);
            for &h in &self.hyps {
                let s = &src.statements[h];
                if s.kind == "$e" {
                    include(&s.formula)
                }
            }
            let mandatory = self
                .hyps
                .iter()
                .copied()
                .filter(|&h| {
                    let s = &src.statements[h];
                    s.kind == "$e" || vars.contains(&s.formula[1])
                })
                .collect();
            let required = self
                .distinct
                .iter()
                .copied()
                .filter(|(x, y)| vars.contains(x) && vars.contains(y))
                .collect();
            Some(Box::new(Rule {
                mandatory,
                required,
            }))
        } else {
            self.hyps.push(id);
            None
        };
        src.statements.push(Statement {
            name,
            kind,
            end: usize::MAX,
            formula: formula.into(),
            rule,
            commit: None,
        });
        Ok(id)
    }
}
impl<'a> Database<'a> {
    pub(super) fn read(
        &mut self,
        emit: &mut impl FnMut(&Summary, &[&str]) -> Result<()>,
    ) -> Result<()> {
        let text = self.text;
        if !text
            .bytes()
            .all(|b| b.is_ascii_graphic() || b.is_ascii_whitespace())
        {
            return Err(bad("expected ASCII database"));
        }
        let mut t = Tokens::new(text);
        let mut env = Environment::default();
        let mut items = Vec::new();
        let at = |x: &str| x.as_ptr() as usize - text.as_ptr() as usize;
        while let Some(first) = t.next()? {
            match first {
                "${" => {
                    env.blocks
                        .push((env.vars.len(), env.hyps.len(), env.distinct.len()));
                    continue;
                }
                "$}" => {
                    env.close(&mut self.src)?;
                    continue;
                }
                _ => (),
            }
            let declaration = matches!(first, "$c" | "$v" | "$d");
            let kind = if declaration { first } else { t.require()? };
            if !declaration && !matches!(kind, "$f" | "$e" | "$a" | "$p") {
                return Err(bad("unknown statement"));
            }
            items.clear();
            let end = if kind == "$p" { "$=" } else { "$." };
            loop {
                let w = t.require()?;
                if w == end {
                    break;
                }
                if w.contains('$') {
                    return Err(bad("unexpected keyword"));
                }
                items.push(w);
            }
            if declaration {
                env.declare(&mut self.src, kind, &items)?;
                continue;
            }
            let id = env
                .statement(&mut self.src, first, kind, &items)
                .map_err(|e| context(first, e))?;
            if kind == "$a" {
                self.stats.axioms += 1
            }
            if kind != "$p" {
                continue;
            }
            let begin = t.require()?;
            if begin == "$." {
                return Err(bad(format!("{first}: empty proof")));
            }
            let end = loop {
                let w = t.require()?;
                if w == "$." {
                    break at(w);
                }
                if w.contains('$') {
                    return Err(bad("unexpected proof keyword"));
                }
            };
            let span = (at(begin), end);
            self.verify_next(id, span, &env.distinct, emit)
                .map_err(|e| context(first, e))?;
        }
        if !env.blocks.is_empty() {
            return Err(bad("unclosed block"));
        }
        Ok(())
    }
}

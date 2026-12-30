//! Canonical ropes by default. A trusted comparison backend can retain original joins.
//! Each canonical branch has the largest power-of-two left width strictly below its length.
use super::*;
pub(crate) type Id = usize;

#[derive(Clone, Copy, Debug)]
enum Part {
    Empty,
    Atom(Id),
    Pair(Id, Id),
}
#[derive(Clone, Copy, Debug)]
struct Seq {
    part: Part,
    len: usize,
}
#[derive(Debug)]
pub struct Arena {
    ordered: bool,
    atoms: Vec<String>,
    symbols: BTreeMap<String, Id>,
    // Body 0 is the empty sequence. Typed values and bodies have separate IDs.
    seq: Vec<Seq>,
    leaves: BTreeMap<Id, Id>,
    pairs: BTreeMap<(Id, Id), Id>,
    joins: BTreeMap<(Id, Id), Id>,
    cuts: BTreeMap<(Id, usize), (Id, Id)>,
    typed: Vec<(Id, Id)>,
    formulas: BTreeMap<(Id, Id), Id>,
}
impl Default for Arena {
    fn default() -> Self {
        Self::new()
    }
}
impl Arena {
    pub fn new() -> Self {
        Self {
            ordered: false,
            atoms: vec![],
            symbols: BTreeMap::new(),
            seq: vec![Seq {
                part: Part::Empty,
                len: 0,
            }],
            leaves: BTreeMap::new(),
            pairs: BTreeMap::new(),
            joins: BTreeMap::new(),
            cuts: BTreeMap::new(),
            typed: vec![],
            formulas: BTreeMap::new(),
        }
    }
    /// Preserve the construction DAG for a verifier that checks extensional equality.
    pub fn ordered() -> Self {
        Self {
            ordered: true,
            ..Self::new()
        }
    }
    pub fn children(&self, body: Id) -> Option<(Id, Id)> {
        if let Part::Pair(l, r) = self.seq[body].part {
            Some((l, r))
        } else {
            None
        }
    }
    pub fn compact(&mut self) {
        self.symbols.clear();
        self.leaves.clear();
        self.pairs.clear();
        self.joins.clear();
        self.cuts.clear();
        self.formulas.clear();
    }
    fn symbol(&mut self, s: &str) -> Id {
        if let Some(&id) = self.symbols.get(s) {
            return id;
        }
        let id = self.atoms.len();
        self.atoms.push(s.into());
        self.symbols.insert(s.into(), id);
        id
    }
    pub fn leaf(&mut self, s: &str) -> Id {
        let atom = self.symbol(s);
        *self.leaves.entry(atom).or_insert_with(|| {
            let id = self.seq.len();
            self.seq.push(Seq {
                part: Part::Atom(atom),
                len: 1,
            });
            id
        })
    }
    pub fn size(&self, id: Id) -> usize {
        self.seq[id].len
    }
    pub fn typed(&mut self, head: &str, body: Id) -> Id {
        let key = (self.symbol(head), body);
        *self.formulas.entry(key).or_insert_with(|| {
            let id = self.typed.len();
            self.typed.push(key);
            id
        })
    }
    pub fn formula(&self, id: Id) -> (&str, Id) {
        let (ty, body) = self.typed[id];
        (&self.atoms[ty], body)
    }
    pub fn value(&self, s: &str) -> Result<Id> {
        s.parse::<usize>()
            .ok()
            .filter(|&id| id < self.typed.len())
            .ok_or_else(|| bad("unknown value"))
    }
    pub fn unique(&self) -> usize {
        self.seq.len()
    }
    pub fn values(&self) -> usize {
        self.typed.len()
    }
    /// Normalizing a shifted repetition can generate many different blocks.
    /// Bound structural records, separately from the input and output budgets.
    fn room(&self) -> Result<()> {
        if self.pairs.len() + self.joins.len() + self.cuts.len() >= 131_072 {
            return Err(limit("sequence normalization budget exceeded"));
        }
        Ok(())
    }
    fn split(&mut self, id: Id, n: usize) -> Result<(Id, Id)> {
        if n == 0 {
            return Ok((0, id));
        }
        if self.size(id) == n {
            return Ok((id, 0));
        }
        if let Some(&pair) = self.cuts.get(&(id, n)) {
            return Ok(pair);
        }
        let Part::Pair(a, b) = self.seq[id].part else {
            return Err(bad("invalid sequence split"));
        };
        let width = self.size(a);
        if n == width {
            return Ok((a, b));
        }
        let result = if n < width {
            let (x, y) = self.split(a, n)?;
            (x, self.join(y, b)?)
        } else {
            let (x, y) = self.split(b, n - width)?;
            (self.join(a, x)?, y)
        };
        self.room()?;
        self.cuts.insert((id, n), result);
        Ok(result)
    }
    pub fn join(&mut self, x: Id, y: Id) -> Result<Id> {
        if x == 0 {
            return Ok(y);
        }
        if y == 0 {
            return Ok(x);
        }
        if let Some(&id) = self.pairs.get(&(x, y)).or_else(|| self.joins.get(&(x, y))) {
            return Ok(id);
        }
        let w = self.size(x);
        let len = w
            .checked_add(self.size(y))
            .filter(|&len| len < usize::MAX)
            .ok_or_else(|| limit("token count exceeds the addressable range"))?;
        let pivot = if self.ordered {
            w
        } else {
            1usize << (len - 1).ilog2()
        };
        let (a, b) = if w == pivot {
            (x, y)
        } else if w > pivot {
            let (a, r) = self.split(x, pivot)?;
            (a, self.join(r, y)?)
        } else {
            let (l, b) = self.split(y, pivot - w)?;
            (self.join(x, l)?, b)
        };
        self.room()?;
        let id = *self.pairs.entry((a, b)).or_insert_with(|| {
            let id = self.seq.len();
            self.seq.push(Seq {
                part: Part::Pair(a, b),
                len,
            });
            id
        });
        if w != pivot {
            self.room()?;
            self.joins.insert((x, y), id);
        }
        Ok(id)
    }
    pub fn assemble(&mut self, ids: &[Id]) -> Result<Id> {
        match ids {
            [] => Ok(0),
            [x] => Ok(*x),
            _ => {
                let split = ids.len() / 2;
                let left = self.assemble(&ids[..split])?;
                let right = self.assemble(&ids[split..])?;
                self.join(left, right)
            }
        }
    }
    pub fn literal(&mut self, text: &str) -> Result<Id> {
        let mut tokens = text.split_ascii_whitespace();
        let ty = tokens.next().ok_or_else(|| bad("missing typecode"))?;
        let parts = tokens.map(|t| self.leaf(t)).collect::<Vec<_>>();
        let body = self.assemble(&parts)?;
        Ok(self.typed(ty, body))
    }
    pub fn token(&self, value: Id, pos: usize) -> Result<&str> {
        let (ty, mut id) = self.formula(value);
        if pos == 0 {
            return Ok(ty);
        }
        if pos > self.size(id) {
            return Err(bad("token position out of range"));
        }
        let mut i = pos - 1;
        loop {
            match self.seq[id].part {
                Part::Empty => return Err(bad("empty sequence")),
                Part::Atom(a) => return Ok(&self.atoms[a]),
                Part::Pair(x, y) => {
                    if i < self.size(x) {
                        id = x
                    } else {
                        i -= self.size(x);
                        id = y
                    }
                }
            }
        }
    }
    /// Skip equal canonical subtrees, including a huge common prefix.
    pub(crate) fn difference(&mut self, a: Id, b: Id) -> Result<usize> {
        if self.ordered {
            return Err(bad("ordered values need a comparison backend"));
        }
        if self.typed[a].0 != self.typed[b].0 {
            return Ok(0);
        }
        let (x, y) = (self.typed[a].1, self.typed[b].1);
        let common = self.size(x).min(self.size(y));
        let mut left = self.split(x, common)?.0;
        let mut right = self.split(y, common)?.0;
        if left == right {
            return Ok(1 + common);
        }
        let mut first = 1;
        while let (Part::Pair(l, r), Part::Pair(m, n)) = (self.seq[left].part, self.seq[right].part)
        {
            if l == m {
                first += self.size(l);
                left = r;
                right = n
            } else {
                left = l;
                right = m
            }
        }
        Ok(first)
    }
    /// $d depends only on the set of variable symbols in each image.
    pub fn evidence(&self, value: Id, vars: &BTreeSet<String>) -> String {
        let (ty, body) = self.formula(value);
        let mut result = ty.to_owned();
        let mut pending = vec![body];
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            match self.seq[id].part {
                Part::Atom(atom) if vars.contains(&self.atoms[atom]) => {
                    result.push(' ');
                    result.push_str(&self.atoms[atom]);
                }
                Part::Pair(l, r) => {
                    pending.push(r);
                    pending.push(l);
                }
                _ => {}
            }
        }
        result
    }
    pub fn render(&self, value: Id, max_tokens: usize) -> Result<String> {
        let (head, body) = self.formula(value);
        let len = self.size(body);
        if len >= max_tokens {
            return Err(limit("render token budget exceeded"));
        }
        let mut out = head.to_owned();
        out.try_reserve(len.checked_mul(2).ok_or_else(|| limit("output too long"))?)
            .map_err(limit)?;
        let mut pending = vec![body];
        while let Some(id) = pending.pop() {
            match self.seq[id].part {
                Part::Empty => {}
                Part::Atom(a) => {
                    let token = &self.atoms[a];
                    out.try_reserve(token.len() + 1).map_err(limit)?;
                    out.push(' ');
                    out.push_str(token)
                }
                Part::Pair(x, y) => {
                    pending.push(y);
                    pending.push(x)
                }
            }
        }
        Ok(out)
    }
    pub fn sequence_row(&self, i: Id) -> Vec<String> {
        let s = self.seq[i];
        let (k, x, y) = match s.part {
            Part::Empty => ("empty", "-".into(), "-".into()),
            Part::Atom(a) => ("symbol", a.to_string(), "-".into()),
            Part::Pair(l, r) => ("concat", l.to_string(), r.to_string()),
        };
        vec![i.to_string(), k.into(), s.len.to_string(), x, y]
    }
    pub fn relations(&self) -> Result<(Table, Table, Table)> {
        let mut symbols = table(include_str!(
            "../packages/expression/data/symbol-names.relation"
        ))?;
        let mut sequences = table(include_str!(
            "../packages/expression/data/sequence-nodes.relation"
        ))?;
        let mut formulas = table(include_str!(
            "../packages/expression/data/typed-values.relation"
        ))?;
        for (i, s) in self.atoms.iter().enumerate() {
            symbols.rows.push(vec![i.to_string(), s.clone()])
        }
        sequences.rows = (0..self.unique()).map(|id| self.sequence_row(id)).collect();
        for (i, &(ty, body)) in self.typed.iter().enumerate() {
            formulas
                .rows
                .push(vec![i.to_string(), ty.to_string(), body.to_string()]);
        }
        Ok((symbols, sequences, formulas))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_sequence_equality_ignores_construction_boundaries() -> Result<()> {
        let mut a = Arena::new();
        let direct = a.literal("wff A B C")?;
        let distinct = a.literal("wff A BC")?;
        assert_ne!(direct, distinct);
        let alt = a.literal("class A B C")?;
        assert_ne!(direct, alt);
        assert_eq!(a.formula(direct).1, a.formula(alt).1);
        assert_eq!(a.difference(direct, distinct)?, 2);
        assert_eq!(a.difference(direct, alt)?, 0);
        let mut state = 123u32;
        let mut next = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state as usize
        };
        for n in 0..=128 {
            let mut a = Arena::new();
            let words = (0..n)
                .map(|_| ["A", "B", "(", ")", "AB"][next() % 5])
                .collect::<Vec<_>>();
            let flat = std::iter::once("wff")
                .chain(words.iter().copied())
                .collect::<Vec<_>>()
                .join(" ");
            let expected = a.literal(&flat)?;
            let body = a.formula(expected).1;
            let mut v = words.iter().map(|t| a.leaf(t)).collect::<Vec<_>>();
            while v.len() > 1 {
                let i = next() % (v.len() - 1);
                let r = v.remove(i + 1);
                v[i] = a.join(v[i], r)?;
            }
            assert_eq!(body, v.first().copied().unwrap_or(0));
            assert_eq!(a.render(expected, n + 1)?, flat);
            assert!(a.render(expected, n).is_err());
            for i in 0..=n {
                let (x, y) = a.split(body, i)?;
                assert_eq!((a.size(x), a.size(y)), (i, n - i));
                assert_eq!(a.join(x, y)?, body);
                if i < n {
                    let prefix = a.typed("wff", x);
                    assert_eq!(a.difference(expected, prefix)?, i + 1);
                    assert_eq!(a.token(expected, i + 1)?, words[i]);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn skip_an_exponential_prefix_even_when_the_ends_differ() -> Result<()> {
        let mut a = Arena::new();
        let mut x = a.leaf("x");
        let depth = usize::BITS - 4;
        for _ in 0..depth {
            x = a.join(x, x)?;
        }
        let y = a.leaf("y");
        let z = a.leaf("z");
        let xy = a.join(x, y)?;
        let xz = a.join(x, z)?;
        let xzz = a.join(xz, z)?;
        let p = a.typed("wff", xy);
        let q = a.typed("wff", xzz);
        let r = a.typed("wff", xz);
        assert_eq!(a.difference(p, q)?, (1usize << depth) + 1);
        assert_eq!(a.difference(r, q)?, (1usize << depth) + 2);
        assert_eq!(
            a.evidence(p, &BTreeSet::from(["x".into(), "y".into()])),
            "wff x y"
        );
        assert!(a.unique() < depth as usize + 12);
        Ok(())
    }
}

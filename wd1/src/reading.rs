//! Expand an ordered relation of parts. Names of reading strategies, links,
//! candidate projections and predicate dictionaries come from data.
use crate::{invalid, math::Numbers, Table};
use ontog::{bound::Bound, PyRandom};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io,
};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Key(String, String),
    Position,
    Facts,
    Sequence(String),
    Conditions(Vec<String>),
}

pub struct Reader {
    recipes: BTreeMap<String, Vec<Step>>,
}

// A selection projects one named slot. A position belongs to the source
// occurrence, outside the tuple. Refuse a collision instead of shadowing data.
fn projection(pattern: &str) -> io::Result<Step> {
    let rule = Bound::new(pattern, pattern)?;
    let [(kind, role)] = rule.keys.as_slice() else {
        return Err(invalid("expected a single named identity"));
    };
    if pattern != format!("{{{kind}:{role}}}") {
        return Err(invalid("expected a single named identity"));
    }
    Ok(
        if (kind.as_str(), role.as_str()) == ("occurrence", "index") {
            Step::Position
        } else {
            Step::Key(kind.clone(), role.clone())
        },
    )
}

// A linear binary template keeps every fragment exactly once, in order.
// Evaluate it on two empty arguments to get the glue. Joining once avoids
// copying the whole prefix at every step of a long story.
fn link(pattern: &str) -> io::Result<Step> {
    let rule = Bound::new(pattern, pattern)?;
    let [sep, _] = rule.expand::<io::Error>(|_, _| Ok([String::new(), String::new()]))?;
    if pattern != format!("{{text:before}}{sep}{{text:next}}") {
        return Err(invalid("invalid ordered link"));
    }
    Ok(Step::Sequence(sep))
}

impl Reader {
    pub fn from_tables(
        parts: &Table,
        choices: &Table,
        links: &Table,
        predicates: &Table,
    ) -> io::Result<Self> {
        let reader = Self::new(parts, choices, links, predicates)?;
        // The seed reads the declarations as facts. Their own interpretation
        // must agree, including for future bodies with more than one record.
        for (file, table) in [
            ("parts.schemeta", parts),
            ("choices.schemeta", choices),
            ("links.schemeta", links),
            ("predicates.schemeta", predicates),
        ] {
            let plan = reader.plan(file, table)?;
            if !plan.is_identity() {
                return Err(invalid("the declarations must recover themselves as facts"));
            }
        }
        Ok(reader)
    }
    fn new(parts: &Table, choices: &Table, links: &Table, predicates: &Table) -> io::Result<Self> {
        let mut recipes = BTreeMap::from([("facts".to_string(), vec![Step::Facts])]);
        let mut define = |key: &str, step: Step| {
            if recipes.insert(key.to_owned(), vec![step]).is_some() {
                return Err(invalid(format!("ambiguous definition {key}")));
            }
            Ok(())
        };
        for (name, pattern) in choices
            .column("choice")?
            .into_iter()
            .zip(choices.column("identity")?)
        {
            define(name, projection(pattern)?)?;
        }
        for (name, pattern) in links
            .column("sequence")?
            .into_iter()
            .zip(links.column("link")?)
        {
            define(name, link(pattern)?)?;
        }
        let mut sets = BTreeMap::<&str, Vec<String>>::new();
        for (name, p) in predicates
            .column("conditions")?
            .into_iter()
            .zip(predicates.column("predicate")?)
        {
            let list = sets.entry(name).or_default();
            if !p.chars().all(|x| x.is_ascii_alphanumeric() || x == '-')
                || list.iter().any(|x| x == p)
            {
                return Err(invalid(format!("invalid or repeated predicate {p}")));
            }
            list.push(p.to_owned());
        }
        for (name, set) in sets {
            define(name, Step::Conditions(set))?;
        }
        // Repeated left sides are ordered parts, never an implicit lottery.
        let mut edges: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (a, b) in parts
            .column("whole")?
            .into_iter()
            .zip(parts.column("part")?)
        {
            if recipes.contains_key(a) {
                return Err(invalid(format!("ambiguous definition {a}")));
            }
            edges.entry(a).or_default().push(b);
        }
        fn expand<'a>(
            name: &'a str,
            edges: &BTreeMap<&'a str, Vec<&'a str>>,
            stack: &mut HashSet<&'a str>,
            recipes: &mut BTreeMap<String, Vec<Step>>,
        ) -> io::Result<()> {
            if recipes.contains_key(name) {
                return Ok(());
            }
            if !stack.insert(name) {
                return Err(invalid(format!("cycle at {name}")));
            }
            let parts = edges
                .get(name)
                .ok_or_else(|| invalid(format!("unknown part {name}")))?;
            let mut steps = vec![];
            let mut roles = HashSet::new();
            for part in parts {
                expand(part, edges, stack, recipes)?;
                for step in &recipes[*part] {
                    if steps.last().is_some_and(|s| !matches!(s, Step::Key(..))) {
                        return Err(invalid(format!("part after a terminal in {name}")));
                    }
                    if let Step::Key(_, k) = step {
                        if !roles.insert(k.clone()) {
                            return Err(invalid(format!("role {k} chosen twice in {name}")));
                        }
                    }
                    steps.push(step.clone());
                }
            }
            stack.remove(name);
            recipes.insert(name.to_owned(), steps);
            Ok(())
        }
        for name in edges.keys() {
            expand(name, &edges, &mut HashSet::new(), &mut recipes)?;
        }
        Ok(Self { recipes })
    }

    pub fn predicates(&self, kind: &str) -> Option<&[String]> {
        match self.recipes.get(kind)?.last()? {
            Step::Conditions(set) => Some(set),
            _ => None,
        }
    }
    pub fn plan<'a>(&self, file: &str, table: &'a Table) -> io::Result<Plan<'a>> {
        let (instance, kind) = file
            .rsplit_once('.')
            .filter(|(s, _)| !s.is_empty())
            .ok_or_else(|| invalid("expected instance.kind"))?;
        let steps = self
            .recipes
            .get(kind)
            .ok_or_else(|| invalid(format!("{instance}: no reading for {kind}")))?;
        let mut keys = vec![];
        for step in steps {
            match step {
                Step::Key(ty, k) => {
                    let j = table.index(k)?;
                    if table.keys[j].0 != *ty {
                        return Err(invalid(format!("expected {ty}:{k}")));
                    }
                    keys.push(j);
                }
                Step::Position
                    if table
                        .keys
                        .iter()
                        .any(|(t, r)| t == "occurrence" && r == "index") =>
                {
                    return Err(invalid("ambiguous occurrence:index"))
                }
                _ => (),
            }
        }
        let end = steps.last().ok_or_else(|| invalid("empty reading"))?;
        if table.rows.is_empty() && *end != Step::Facts {
            return Err(invalid("empty input"));
        }
        if table.rows.is_empty() && !keys.is_empty() {
            return Err(invalid("empty choice"));
        }
        // A standalone vocabulary needs no per-position index.
        let tree = if keys.is_empty() && *end == Step::Position {
            Group::Direct
        } else {
            Group::build(table, (0..table.rows.len()).collect(), &keys, end)?
        };
        Ok(Plan { table, keys, tree })
    }
}

// The index holds row numbers. Even a large combination of spellings or
// template expansions never appears in it. Vectors, not map order, define draws.
enum Group {
    Direct,
    OneOf(Vec<Group>),
    Positions(Vec<usize>),
    Unique(usize),
    Rows(Vec<usize>),
    Sequence(Vec<usize>, String),
    Conditions(Vec<usize>, Vec<String>),
}
impl Group {
    fn build(t: &Table, ids: Vec<usize>, keys: &[usize], end: &Step) -> io::Result<Self> {
        if let Some((&k, rest)) = keys.split_first() {
            let mut first = HashMap::new();
            let mut groups = Vec::<Vec<usize>>::new();
            for i in ids {
                let j = first.entry(&t.rows[i][k]).or_insert_with(|| {
                    groups.push(vec![]);
                    groups.len() - 1
                });
                groups[*j].push(i);
            }
            return Ok(Self::OneOf(
                groups
                    .into_iter()
                    .map(|g| Self::build(t, g, rest, end))
                    .collect::<io::Result<_>>()?,
            ));
        }
        Ok(match end {
            Step::Position => Self::Positions(ids),
            Step::Key(..) if ids.len() == 1 => Self::Unique(ids[0]),
            Step::Key(..) => {
                return Err(invalid(
                    "non-unique terminal key: give remaining records an explicit reading",
                ))
            }
            Step::Facts => Self::Rows(ids),
            Step::Sequence(sep) => Self::Sequence(ids, sep.clone()),
            Step::Conditions(set) => Self::Conditions(ids, set.clone()),
        })
    }
}

pub struct Plan<'a> {
    table: &'a Table,
    keys: Vec<usize>,
    tree: Group,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Output {
    Rows(Table),
    // Each column contains ordered fragments of ONE unit. Only the legacy
    // bridge encodes its boundaries as ｜. The source strings stay intact.
    Sequence(BTreeMap<String, Vec<String>>, String),
    Solved(Option<Numbers>),
}
impl Output {
    pub fn rows(self) -> io::Result<Table> {
        match self {
            Self::Rows(t) => Ok(t),
            _ => Err(invalid("expected rows")),
        }
    }
    pub fn fragments(&self, role: &str) -> io::Result<&[String]> {
        match self {
            Self::Sequence(seq, _) => seq
                .get(role)
                .map(|v| v.as_slice())
                .ok_or_else(|| invalid(format!("missing {role}"))),
            _ => Err(invalid("expected one ordered unit")),
        }
    }
    pub fn text(&self, role: &str) -> io::Result<String> {
        let Self::Sequence(_, sep) = self else {
            return Err(invalid("expected sequence"));
        };
        Ok(self.fragments(role)?.join(sep))
    }
    pub fn solution(self) -> io::Result<Option<Numbers>> {
        match self {
            Self::Solved(s) => Ok(s),
            _ => Err(invalid("expected conditions")),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    pub output: Output,
    /// (chosen position, number of candidates), including singleton choices.
    pub draws: Vec<(usize, usize)>,
}

impl Run {
    // A witness records decisions, not the generator's internal state.
    pub fn witness(&self) -> io::Result<Table> {
        let mut record = String::from("{number:size}｜{number:index}");
        for &(j, n) in &self.draws {
            record.push_str(&format!("\n\n{n}\n{j}"));
        }
        Table::parse("draws.relation", &record)
    }
}

impl Plan<'_> {
    // Compile choices without sampling them. A sequence already denotes a
    // single unit. Its enclosing template still has the original root draw.
    pub fn paired(&self) -> io::Result<Option<Vec<ontog::Pair>>> {
        if self.table.keys.len() != 2 || !["zh", "en"].iter().all(|k| self.table.index(k).is_ok()) {
            return Ok(None);
        }
        match &self.tree {
            Group::Direct => {
                let z = self.table.index("zh")?;
                let e = self.table.index("en")?;
                Ok(Some(
                    self.table
                        .rows
                        .iter()
                        .map(|r| [r[z].clone(), r[e].clone()])
                        .collect(),
                ))
            }
            Group::Sequence(..) => {
                let no_draw = Table::parse("empty.relation", "{number:size}｜{number:index}")?;
                let run = self.replay(&no_draw, |_, _| Err(invalid("unexpected solver")))?;
                if self.table.rows.iter().flatten().any(|s| s.contains('｜')) {
                    return Err(invalid("reserved article separator"));
                }
                Ok(Some(vec![[run.output.text("zh")?, run.output.text("en")?]]))
            }
            _ => Ok(None),
        }
    }
    pub fn key_order(&self) -> &[usize] {
        &self.keys
    }
    pub fn is_identity(&self) -> bool {
        matches!(self.tree, Group::Rows(_))
    }
    pub fn read(&self, random: &mut PyRandom) -> io::Result<Run> {
        self.run(random, |_, _| Err(invalid("missing constraint solver")))
    }
    pub fn run(
        &self,
        random: &mut PyRandom,
        solve: impl FnOnce(&Table, &[String]) -> io::Result<Option<Numbers>>,
    ) -> io::Result<Run> {
        self.evaluate(|n| Ok(random.below(n)), solve)
    }
    pub fn replay(
        &self,
        decisions: &Table,
        solve: impl FnOnce(&Table, &[String]) -> io::Result<Option<Numbers>>,
    ) -> io::Result<Run> {
        let mut rows = decisions
            .column("size")?
            .into_iter()
            .zip(decisions.column("index")?);
        let result = self.evaluate(
            |n| {
                let (size, index) = rows.next().ok_or_else(|| invalid("missing draw"))?;
                if size.parse::<usize>().ok() != Some(n) {
                    return Err(invalid("candidate count mismatch"));
                }
                index.parse::<usize>().map_err(|_| invalid("invalid index"))
            },
            solve,
        )?;
        if rows.next().is_some() {
            return Err(invalid("surplus draw"));
        }
        Ok(result)
    }
    fn evaluate(
        &self,
        mut choose: impl FnMut(usize) -> io::Result<usize>,
        solve: impl FnOnce(&Table, &[String]) -> io::Result<Option<Numbers>>,
    ) -> io::Result<Run> {
        let mut draws = vec![];
        let mut draw = |size| {
            let j = choose(size)?;
            if j >= size {
                return Err(invalid("draw out of range"));
            }
            draws.push((j, size));
            Ok(j)
        };
        let subset = |ids: &[usize]| Table {
            keys: self.table.keys.clone(),
            rows: ids.iter().map(|i| self.table.rows[*i].clone()).collect(),
        };
        let mut node = &self.tree;
        let output = loop {
            match node {
                Group::Direct => break Output::Rows(subset(&[draw(self.table.rows.len())?])),
                Group::OneOf(groups) => node = &groups[draw(groups.len())?],
                Group::Positions(ids) => break Output::Rows(subset(&[ids[draw(ids.len())?]])),
                Group::Unique(i) => break Output::Rows(subset(&[*i])),
                Group::Rows(ids) => break Output::Rows(subset(ids)),
                Group::Sequence(ids, sep) => {
                    let seq = self
                        .table
                        .keys
                        .iter()
                        .enumerate()
                        .map(|(j, (_, role))| {
                            // A group identifier is bound once. Repeated fragments
                            // in all other columns retain their multiplicity.
                            let positions = if self.keys.contains(&j) {
                                &ids[..1]
                            } else {
                                &ids[..]
                            };
                            let items = positions
                                .iter()
                                .map(|i| self.table.rows[*i][j].clone())
                                .collect();
                            (role.clone(), items)
                        })
                        .collect();
                    break Output::Sequence(seq, sep.clone());
                }
                Group::Conditions(ids, set) => break Output::Solved(solve(&subset(ids), set)?),
            }
        };
        Ok(Run { draws, output })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(entries: &str) -> io::Result<Reader> {
        let file = |s| Table::parse("test.schemeta", s);
        Reader::new(
            &file(&format!("{{relation:whole}}｜{{relation:part}}\n\n{entries}"))?,
            &file("{relation:choice}｜{template:identity}\n\nfirst\n{code:a}\n\nsecond\n{code:b}\n\nlot\n{occurrence:index}")?,
            &file("{relation:sequence}｜{template:link}\n\nlines\n{text:before} / {text:next}")?,
            &file("{relation:conditions}｜{relation:predicate}\n\nall\nproduct")?)
    }
    #[test]
    fn reject_invalid_definitions() {
        for data in [
            "x\nx",
            "x\ny\n\ny\nx",
            "x\nunknown",
            "lot\nlines",
            "x\nlines\n\nx\nfirst",
            "x\nfirst\n\nx\nfirst",
            "x\nall\n\nx\nlot",
        ] {
            assert!(read(data).is_err(), "{data}")
        }
        for pattern in [
            "{text:next}{text:before}",
            "{text:before}{text:before}{text:next}",
            "{text:before}...",
        ] {
            assert!(link(pattern).is_err());
        }
        for pattern in ["{code:a}{code:b}", "{code}", "prefix{code:a}"] {
            assert!(projection(pattern).is_err());
        }
    }
    #[test]
    fn fail_closed_before_drawing() -> io::Result<()> {
        let r = read("x\nfirst")?;
        let parse = |s| Table::parse("source.x", s);
        for text in [
            "{code:a}",
            "{code:b}\n\nA",
            "{other:a}\n\nA",
            "{code:a}\n\nA\n\nA",
        ] {
            assert!(r.plan("source.x", &parse(text)?).is_err())
        }
        assert!(r
            .plan("source.lot", &parse("{occurrence:index}\n\n1")?)
            .is_err());
        assert!(r.plan("source.y", &parse("{code:a}\n\n1")?).is_err());
        assert!(r.plan("source.lot", &parse("{code:a}")?).is_err());
        assert!(r.plan("source.facts", &parse("{code:a}")?).is_ok());
        Ok(())
    }
    #[test]
    fn a_new_composition_chooses_a_group_then_a_position() -> io::Result<()> {
        let r = read("surprise\nfirst\n\nsurprise\nlot")?;
        let t = Table::parse(
            "x.surprise",
            "{code:a}｜{code:b}\n\nA\n0\n\nB\n1\n\nA\n0\n\nA\n2",
        )?;
        let p = r.plan("x.surprise", &t)?;
        for seed in 0..400 {
            let mut rng = PyRandom::new(seed);
            let mut reference = rng.clone();
            let i = reference.below(2);
            let group = if i == 0 { vec![0, 2, 3] } else { vec![1] };
            let j = reference.below(group.len());
            let run = p.read(&mut rng)?;
            assert_eq!(run.draws, [(i, 2), (j, group.len())]);
            assert_eq!(run.output.rows()?.rows, [t.rows[group[j]].clone()]);
            assert_eq!(rng.state(), reference.state());
        }
        Ok(())
    }
    #[test]
    fn part_order_matters_column_order_does_not() -> io::Result<()> {
        let r = read("x\nfirst\n\nx\nsecond\n\ny\nsecond\n\ny\nfirst")?;
        let t = Table::parse("a.x", "{code:a}｜{code:b}\n\nA\n1\n\nA\n2\n\nB\n3")?;
        let t2 = Table::parse("b.x", "{code:b}｜{code:a}\n\n1\nA\n\n2\nA\n\n3\nB")?;
        let p = r.plan("a.x", &t)?;
        let q = r.plan("b.x", &t2)?;
        let reversed = r.plan("a.y", &t)?;
        for seed in 0..100 {
            let a = p.read(&mut PyRandom::new(seed))?;
            let b = q.read(&mut PyRandom::new(seed))?;
            assert_eq!(a.draws, b.draws);
            assert_eq!(a.draws[0].1, 2);
            let x = a.output.rows()?;
            let y = b.output.rows()?;
            for key in ["a", "b"] {
                assert_eq!(x.one(&[], key)?, y.one(&[], key)?)
            }
            let y = reversed.read(&mut PyRandom::new(seed))?;
            assert_eq!((y.draws[0].1, y.draws[1].1), (3, 1));
        }
        Ok(())
    }
    #[test]
    fn verify_witness_shape_and_range() -> io::Result<()> {
        let r = read("x\nlot")?;
        let t = Table::parse("a.x", "{code:b}\n\n0\n\n1")?;
        let plan = r.plan("a.x", &t)?;
        let replay = |s| {
            plan.replay(
                &Table::parse(
                    "d.relation",
                    &format!("{{number:index}}｜{{number:size}}\n\n{s}"),
                )?,
                |_, _| unreachable!(),
            )
        };
        assert_eq!(replay("1\n2")?.output.rows()?.one(&[], "b")?, "1");
        for s in ["", "1\n3", "2\n2", "-1\n2", "1\n2\n\n0\n1"] {
            assert!(replay(s).is_err(), "{s}")
        }
        Ok(())
    }

    #[test]
    fn conditions_only_receive_the_selected_group() -> io::Result<()> {
        let r = read("x\nfirst\n\nx\nall")?;
        let t = Table::parse("a.x", "{code:a}｜{code:b}\n\nA\nvalid\n\nB\nunread")?;
        let plan = r.plan("a.x", &t)?;
        let witness = Table::parse("d.relation", "{number:size}｜{number:index}\n\n2\n0")?;
        let result = plan.replay(&witness, |group, set| {
            assert_eq!(group.one(&[], "b")?, "valid");
            assert_eq!(set, ["product"]);
            Ok(None)
        })?;
        assert_eq!(result.output, Output::Solved(None));
        assert_eq!(result.draws, [(0, 2)]);
        Ok(())
    }
}

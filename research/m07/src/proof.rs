//! The stack, bindings and saved positions belong to one proof. References
//! to established assertions use their interfaces and never borrow their DAGs.
use super::*;
use source::{pair, Rule, Tokens};
use std::collections::{HashMap, HashSet};
#[derive(Clone, Copy, Debug)]
pub(super) struct Value {
    pub ty: Sym,
    pub body: usize,
}
#[derive(Debug)]
pub(super) enum Effect {
    Label(Id),
    Read(usize),
}
#[derive(Debug)]
pub(super) struct Step {
    pub source: Effect,
    pub value: Value,
    pub offset: usize,
    pub first: usize,
}
#[derive(Debug)]
pub(super) struct Check {
    pub label: Id,
    pub consumer: Option<usize>,
    pub producer: usize,
    pub expected: Value,
}
#[derive(Debug)]
pub(super) struct Graph {
    pub arena: interval::Arena,
    pub steps: Vec<Step>,
    pub arguments: Vec<usize>,
    pub checks: Vec<Check>,
    pub saves: Vec<(usize, usize)>,
    pub reads: usize,
}
struct Run<'s, 'a> {
    db: &'s Source<'a>,
    goal: Id,
    graph: Graph,
    stack: Vec<usize>,
    subst: Vec<usize>,
    // A body may represent exponentially many tokens. Only variables in
    // requested $d images are visited, once per distinct body.
    vars: HashMap<usize, Vec<Sym>>,
    active: &'s [Pair],
    pending: Vec<usize>,
    deps: Vec<Id>,
    seen: HashSet<Id>,
}
pub(super) fn prove(
    db: &Source,
    policy: &interval::Policy,
    goal: Id,
    script: &str,
    active: &[Pair],
) -> Result<(Graph, Vec<Id>)> {
    let mut run = Run {
        db,
        goal,
        graph: Graph {
            arena: interval::Arena::new(policy),
            steps: vec![],
            arguments: vec![],
            checks: vec![],
            saves: vec![],
            reads: 0,
        },
        stack: vec![],
        subst: vec![0; db.symbols.len()],
        vars: HashMap::new(),
        active,
        pending: vec![],
        deps: vec![],
        seen: HashSet::new(),
    };
    run.decode(script)?;
    if run.stack.len() != 1 {
        return Err(bad("final stack height"));
    }
    let expected = run.build(&db.statements[goal].formula, false)?;
    run.check(goal, None, run.stack[0], expected)?;
    Ok((run.graph, run.deps))
}
fn assemble(arena: &mut interval::Arena, seq: &[usize]) -> Result<usize> {
    match seq {
        [] => Ok(0),
        [i] => Ok(*i),
        _ => {
            let (l, r) = seq.split_at(seq.len() / 2);
            let a = assemble(arena, l)?;
            let b = assemble(arena, r)?;
            arena.concat(a, b)
        }
    }
}
impl Run<'_, '_> {
    fn resolve(&self, name: &str) -> Result<Id> {
        let &id = self
            .db
            .labels
            .get(name)
            .ok_or_else(|| bad(format!("unknown label {name}")))?;
        let s = &self.db.statements[id];
        if id >= self.goal || self.goal >= s.end || (s.kind == "$p" && s.commit.is_none()) {
            return Err(bad(format!("inaccessible label {name}")));
        }
        Ok(id)
    }
    fn decode(&mut self, script: &str) -> Result<()> {
        let mut tokens = Tokens::new(script);
        let first = tokens.next()?.ok_or_else(|| bad("empty proof"))?;
        if first != "(" {
            self.step(self.resolve(first)?, 1)?;
            while let Some(name) = tokens.next()? {
                self.step(self.resolve(name)?, self.graph.steps.len() + 1)?;
            }
            return Ok(());
        }
        let required = &self.db.statements[self.goal]
            .rule
            .as_ref()
            .unwrap()
            .mandatory;
        let mut table = required.to_vec();
        loop {
            let name = tokens.next()?.ok_or_else(|| bad("missing close"))?;
            if name == ")" {
                break;
            }
            let id = self.resolve(name)?;
            if required.contains(&id) {
                return Err(bad("mandatory label in header"));
            }
            table.push(id);
        }
        let mut offset = 0;
        let mut prefix = 0usize;
        let mut can_save = false;
        while let Some(word) = tokens.next()? {
            for c in word.bytes() {
                offset += 1;
                let bound = table.len() + self.graph.saves.len();
                match c {
                    b'Z' if can_save => {
                        let &producer = self.stack.last().ok_or_else(|| bad("empty save"))?;
                        self.graph.saves.push((producer, offset));
                        can_save = false;
                    }
                    b'U'..=b'Y' => {
                        prefix = prefix
                            .checked_mul(5)
                            .and_then(|v| v.checked_add((c - b'U' + 1) as usize))
                            .filter(|&v| v <= bound.saturating_sub(1) / 20)
                            .ok_or_else(|| bad("invalid compressed index"))?;
                        can_save = false;
                    }
                    b'A'..=b'T' => {
                        let n = prefix * 20 + (c - b'A') as usize;
                        prefix = 0;
                        if n >= bound {
                            return Err(bad("unknown compressed index"));
                        }
                        if n < table.len() {
                            self.step(table[n], offset)?;
                        } else {
                            let slot = n - table.len();
                            let producer = self.graph.saves[slot].0;
                            let value = self.graph.steps[producer].value;
                            self.graph.reads += 1;
                            self.push(
                                Effect::Read(slot),
                                offset,
                                value,
                                self.graph.arguments.len(),
                            );
                        }
                        can_save = true;
                    }
                    _ => return Err(bad(format!("bad proof character at {offset}"))),
                }
            }
        }
        if prefix > 0 {
            return Err(bad("incomplete compressed index"));
        }
        Ok(())
    }
    fn push(&mut self, source: Effect, offset: usize, value: Value, first: usize) {
        self.stack.push(self.graph.steps.len());
        self.graph.steps.push(Step {
            source,
            value,
            first,
            offset,
        });
    }
    fn build(&mut self, formula: &[Sym], replace: bool) -> Result<Value> {
        self.pending.clear();
        let arena = &mut self.graph.arena;
        for &s in &formula[1..] {
            self.pending
                .push(if replace && self.db.variables[s as usize] {
                    self.subst[s as usize]
                } else {
                    arena.atom(s)
                });
        }
        Ok(Value {
            ty: formula[0],
            body: assemble(arena, &self.pending)?,
        })
    }
    fn check(
        &mut self,
        label: Id,
        consumer: Option<usize>,
        producer: usize,
        expected: Value,
    ) -> Result<()> {
        let received = self.graph.steps[producer].value;
        let arena = &mut self.graph.arena;
        if expected.ty != received.ty || !arena.compare(expected.body, received.body)? {
            let at = if expected.ty != received.ty {
                0
            } else {
                arena.difference().unwrap_or(0)
            };
            let kind = if consumer.is_some() {
                "essential-mismatch"
            } else {
                "claim-mismatch"
            };
            return Err(bad(format!(
                "{kind} {} at token {at}",
                self.db.statements[label].name
            )));
        }
        self.graph.checks.push(Check {
            label,
            consumer,
            producer,
            expected,
        });
        Ok(())
    }
    fn support(&mut self, body: usize) {
        if self.vars.contains_key(&body) {
            return;
        }
        let mut visited = HashSet::new();
        let mut vars = Vec::new();
        self.pending.clear();
        self.pending.push(body);
        let arena = &self.graph.arena;
        while let Some(n) = self.pending.pop() {
            if !visited.insert(n) {
                continue;
            }
            if let Some(s) = arena.symbol(n) {
                if self.db.variables[s as usize] {
                    vars.push(s)
                }
            } else if let Some((l, r)) = arena.children(n) {
                self.pending.push(l);
                self.pending.push(r);
            }
        }
        self.vars.insert(body, vars);
    }
    fn disjoint(&mut self, rule: &Rule) -> Result<()> {
        for &(x, y) in &rule.required {
            let l = self.subst[x as usize];
            let r = self.subst[y as usize];
            self.support(l);
            self.support(r);
            for &a in &self.vars[&l] {
                for &b in &self.vars[&r] {
                    if a == b || !self.active.contains(&pair(a, b)) {
                        return Err(bad("disjoint-failure"));
                    }
                }
            }
        }
        Ok(())
    }
    fn step(&mut self, id: Id, offset: usize) -> Result<()> {
        let s = &self.db.statements[id];
        let first = self.graph.arguments.len();
        let value = if let Some(rule) = &s.rule {
            if self.seen.insert(id) {
                self.deps.push(id)
            }
            let start = self
                .stack
                .len()
                .checked_sub(rule.mandatory.len())
                .ok_or_else(|| bad("stack underflow"))?;
            // All variables in an assertion and its $e's have exactly one
            // mandatory $f. Bind all of them before looking up any image.
            for (i, &h) in rule.mandatory.iter().enumerate() {
                let hyp = &self.db.statements[h];
                if hyp.kind == "$f" {
                    let v = self.graph.steps[self.stack[start + i]].value;
                    if hyp.formula[0] != v.ty {
                        return Err(bad("floating type mismatch"));
                    }
                    self.subst[hyp.formula[1] as usize] = v.body;
                }
            }
            self.disjoint(rule)?;
            for (i, &h) in rule.mandatory.iter().enumerate() {
                let hyp = &self.db.statements[h];
                if hyp.kind == "$e" {
                    let v = self.build(&hyp.formula, true)?;
                    self.check(h, Some(self.graph.steps.len()), self.stack[start + i], v)?;
                }
            }
            self.graph.arguments.extend(self.stack.drain(start..));
            self.build(&s.formula, true)?
        } else {
            self.build(&s.formula, false)?
        };
        self.push(Effect::Label(id), offset, value, first);
        Ok(())
    }
}

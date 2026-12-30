//! A selector is a named projection of the coordinates of a context.
//! Build indexes on asserted keys, never on their Cartesian product.
use super::*;

type Index = BTreeMap<String, BTreeSet<String>>;
struct Selector {
    columns: Vec<usize>,
    values: BTreeMap<Vec<String>, Vec<String>>,
}
pub(super) struct Scopes {
    graph: Graph,
    calendar: Table,
    scenes: BTreeMap<String, usize>,
    selectors: Vec<Selector>,
    keys: BTreeSet<String>,
    records: Table,
    seed: String,
    domain: Vec<(String, Bound)>,
    reasons: String,
}
fn coordinates(row: &[String], indices: &[usize]) -> Vec<String> {
    indices.iter().map(|&i| row[i].clone()).collect()
}
impl Scopes {
    pub(super) fn load(program: &Program, base: &Graph) -> Result<Self> {
        let spec = file(program, "scope")?;
        let read = |name| spec.one(&[], name);
        let calendar = file(program, read("scenes")?)?.clone();
        let mut scenes = BTreeMap::new();
        for (i, name) in calendar.column("scene")?.into_iter().enumerate() {
            if scenes.insert(name.to_owned(), i).is_some() {
                return Err(bad("duplicate scene"));
            }
        }
        let mut selectors = vec![];
        let mut keys = BTreeSet::new();
        let ext = file(program, read("selectors")?)?;
        for name in ext.column("source")? {
            let field = |s| ext.one(&[("source", name)], s);
            let t = file(program, name)?;
            let key = pos(t, field("key")?)?;
            let schema = header(field("match")?)?;
            let columns = |table: &Table| {
                schema
                    .keys
                    .iter()
                    .map(|k| {
                        table
                            .keys
                            .iter()
                            .position(|c| c == k)
                            .ok_or_else(|| bad(format!("unknown scope coordinate {}", k.1)))
                    })
                    .collect::<Result<Vec<_>>>()
            };
            let indices = columns(t)?;
            let mut selector = Selector {
                columns: columns(&calendar)?,
                values: BTreeMap::new(),
            };
            for row in &t.rows {
                let scope = &row[key];
                if !keys.insert(scope.clone()) {
                    return Err(bad(format!("duplicate scope {scope}")));
                }
                let aliases = selector
                    .values
                    .entry(coordinates(row, &indices))
                    .or_default();
                if name == read("scenes")? && !aliases.is_empty() {
                    return Err(bad(format!("duplicate exact coordinates for {scope}")));
                }
                aliases.push(scope.clone());
            }
            selectors.push(selector);
        }
        let graph = Graph::link(program, read("plan")?, "claims", base.edges.clone())?;
        if !graph.affected.contains("evidence") {
            return Err(bad("missing evidence dependency"));
        }
        let records = program.collection("numbers", read("records")?)?;
        let seed = program
            .bundle()
            .catalog
            .resolve("numbers", read("records")?)?
            .to_string();
        // The mutable register is visible through claims. Refuse a direct
        // edge to its immutable seed, which would survive revision.
        let static_seed =
            |k: &str| program.bundle().catalog.resolve("numbers", k).ok() == Some(&*seed);
        if graph.edges.values().any(|e| e.inputs().any(static_seed)) {
            return Err(bad("use claims instead of the seed map"));
        }
        if records.keys
            != header("{source:id}｜{scope:scope}｜{event:event}｜{string:person}")?.keys
        {
            return Err(bad("invalid scoped map columns"));
        }
        let forms = file(program, read("domain")?)?;
        let mut domain = vec![];
        for (event, subject) in forms
            .column("event")?
            .into_iter()
            .zip(forms.column("subject")?)
        {
            domain.push((event.to_string(), Bound::new(subject, subject)?));
        }
        let reasons = read("explanations")?.to_owned();
        file(program, &reasons)?;
        Ok(Self {
            graph,
            calendar,
            scenes,
            selectors,
            keys,
            records: (*records).clone(),
            seed,
            domain,
            reasons,
        })
    }
    fn matches(&self, scene: &str) -> Result<Vec<String>> {
        let i = self
            .scenes
            .get(scene)
            .ok_or_else(|| bad(format!("unknown scene {scene}")))?;
        let mut scopes = vec![];
        for s in &self.selectors {
            if let Some(extents) = s
                .values
                .get(&coordinates(&self.calendar.rows[*i], &s.columns))
            {
                scopes.extend(extents.iter().cloned())
            }
        }
        Ok(scopes)
    }
}
struct View<'a> {
    query: Inquiry<'a>,
    scopes: Vec<String>,
    explanation: Option<Rc<Table>>,
}
/// One parsed question and one register of rules and facts. No scene is solved
/// at insertion time. Readers can keep their old immutable result snapshots.
pub struct Board<'a> {
    plan: &'a Scopes,
    template: Inquiry<'a>,
    records: BTreeMap<String, Vec<String>>,
    index: Index,
    subscribers: Index,
    views: BTreeMap<String, View<'a>>,
    touched: Vec<String>,
}
impl Lab {
    pub fn board(&self, lang: &str, text: &str) -> Result<Board<'_>> {
        self.open_board(self.ask("pending", lang, text)?)
    }
    fn open_board<'a>(&'a self, mut template: Inquiry<'a>) -> Result<Board<'a>> {
        template.graph = &self.scopes.graph;
        let mut board = Board {
            plan: &self.scopes,
            template,
            records: BTreeMap::new(),
            index: Index::new(),
            subscribers: Index::new(),
            views: BTreeMap::new(),
            touched: vec![],
        };
        for row in &self.scopes.records.rows {
            board.put(&row[0], &row[1], &row[2], &row[3])?;
        }
        Ok(board)
    }
    /// Reject only complete proposals. An ambiguous context never draws a winner.
    pub fn generate_board(
        &self,
        scene: &str,
        rng: &mut PyRandom,
        limit: usize,
    ) -> Result<(Pair, usize, Board<'_>)> {
        if !self.scopes.scenes.contains_key(scene) {
            return Err(bad("unknown scene"));
        }
        for i in 1..=limit {
            let pair = self.draw(rng)?;
            let Some(q) = self.parse("pending", "zh", &pair[0])? else {
                continue;
            };
            let mut board = self.open_board(q)?;
            if !board.get(scene, "conclusion")?.rows.is_empty() {
                return Ok((pair, i, board));
            }
        }
        Err(bad("proposal budget exhausted"))
    }
}
impl<'a> Board<'a> {
    pub fn touched(&self) -> &[String] {
        &self.touched
    }
    pub fn opened(&self) -> usize {
        self.views.len()
    }
    pub fn work(&self, scene: &str) -> usize {
        self.views.get(scene).map_or(0, |v| v.query.work)
    }
    pub fn put(&mut self, id: &str, scope: &str, event: &str, person: &str) -> Result<bool> {
        if !valid(id) || !self.plan.keys.contains(scope) {
            return Err(bad("invalid source or scope"));
        }
        let q = &self.template.cache["question"];
        for (kind, pattern) in &self.plan.domain {
            if kind == event {
                let [value, _] = pattern.expand::<Error>(|_, role| {
                    let s = q.one(&[], role)?;
                    Ok([s.into(), s.into()])
                })?;
                if value == person {
                    return Ok(self.revise(
                        id,
                        Some(vec![id.into(), scope.into(), event.into(), person.into()]),
                    ));
                }
            }
        }
        Err(bad("unknown event or inadmissible subject"))
    }
    pub fn delete(&mut self, id: &str) -> Result<bool> {
        Ok(self.revise(id, None))
    }
    fn revise(&mut self, id: &str, next: Option<Vec<String>>) -> bool {
        self.touched.clear();
        if self.records.get(id) == next.as_ref() {
            return false;
        }
        let mut changed = BTreeSet::new();
        if let Some(previous) = self.records.remove(id) {
            let scope = &previous[1];
            self.index.get_mut(scope).unwrap().remove(id);
            changed.insert(scope.clone());
        }
        if let Some(row) = next {
            changed.insert(row[1].clone());
            self.index
                .entry(row[1].clone())
                .or_default()
                .insert(id.into());
            self.records.insert(id.into(), row);
        }
        // A move affects both old and new keys. Empty lookups subscribe too.
        let mut targets = BTreeSet::new();
        for scope in changed {
            if let Some(set) = self.subscribers.get(&scope) {
                targets.extend(set.iter().cloned())
            }
        }
        for scene in targets {
            let view = self.views.get_mut(&scene).unwrap();
            if view.query.cache.contains_key("claims") {
                view.query.invalidate();
                view.explanation = None;
                self.touched.push(scene);
            }
        }
        true
    }
    fn prepare(&mut self, scene: &str, dependent: bool) -> Result<&mut View<'a>> {
        if !self.views.contains_key(scene) {
            let scopes = self.plan.matches(scene)?;
            let mut query = self.template.clone();
            query.scene = scene.into();
            let question = Rc::make_mut(query.cache.get_mut("question").unwrap());
            let i = pos(question, "scene")?;
            question.rows[0][i] = scene.into();
            self.views.insert(
                scene.into(),
                View {
                    query,
                    scopes,
                    explanation: None,
                },
            );
        }
        let view = self.views.get_mut(scene).unwrap();
        if dependent && !view.query.cache.contains_key("claims") {
            let mut claims = Table {
                keys: self.plan.records.keys.clone(),
                rows: vec![],
            };
            claims.keys.push(("scene".into(), "scene".into()));
            for scope in &view.scopes {
                self.subscribers
                    .entry(scope.clone())
                    .or_default()
                    .insert(scene.into());
                if let Some(ids) = self.index.get(scope) {
                    for id in ids {
                        let mut r = self.records[id].clone();
                        r.push(scene.into());
                        claims.rows.push(r);
                    }
                }
            }
            view.query.cache.insert("claims".into(), Rc::new(claims));
        }
        Ok(view)
    }
    pub fn get(&mut self, scene: &str, name: &str) -> Result<Rc<Table>> {
        if !self.plan.graph.edges.contains_key(name)
            && self
                .template
                .lab
                .program
                .bundle()
                .catalog
                .resolve("numbers", name)
                .ok()
                == Some(&self.plan.seed)
        {
            return Err(bad("read claims for live scoped records"));
        }
        let dependent = self.plan.graph.affected.contains(name);
        self.prepare(scene, dependent)?.query.get(name)
    }
    pub fn explain(&mut self, scene: &str) -> Result<Rc<Table>> {
        let spec = &self.plan.reasons;
        let v = self.prepare(scene, true)?;
        if let Some(x) = &v.explanation {
            return Ok(x.clone());
        }
        let mut rows = v.query.render_reasons(spec)?;
        rows.rows.extend(v.query.explain()?.rows);
        let out = Rc::new(rows);
        v.explanation = Some(out.clone());
        Ok(out)
    }
}

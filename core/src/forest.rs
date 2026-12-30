//! A packed union of products. Independent children contribute factors once per slot.
use crate::{PyRandom, Trace};
use num_bigint::BigUint;
use num_integer::Integer;
use num_rational::Ratio;
use num_traits::{One, Zero};
use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};
pub type Probability = Ratio<BigUint>;

pub(crate) struct Branch {
    pub row: usize,
    pub sub: Vec<Forest>,
}
struct Node {
    table: usize,
    n: usize,
    alts: Vec<Branch>,
    count: OnceCell<BigUint>,
    weights: OnceCell<Vec<Probability>>,
    mass: OnceCell<Probability>,
}
#[derive(Clone)]
pub struct Forest(Rc<Node>);

impl Forest {
    pub(crate) fn new(table: usize, n: usize, alts: Vec<Branch>) -> Self {
        Self(Rc::new(Node {
            table,
            n,
            alts,
            count: OnceCell::new(),
            weights: OnceCell::new(),
            mass: OnceCell::new(),
        }))
    }
    pub(crate) fn single_product(&self) -> Option<&[Forest]> {
        match self.0.alts.as_slice() {
            [only] => Some(&only.sub),
            _ => None,
        }
    }
    pub(crate) fn leaf_rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.alts.iter().map(|b| b.row)
    }
    pub(crate) fn range_rows(&self, base: usize, n: usize) -> impl Iterator<Item = usize> + '_ {
        let mut a = self.0.alts.as_slice();
        if a.len() > 8 && (base != 0 || n != self.0.n) {
            let lo = a.partition_point(|b| b.row < base);
            let hi = a.partition_point(|b| b.row < base + n);
            a = &a[lo..hi];
        }
        a.iter().map(|b| b.row)
    }
    pub fn is_empty(&self) -> bool {
        self.0.alts.is_empty()
    }
    pub fn count(&self) -> &BigUint {
        self.0.count.get_or_init(|| {
            if self.0.alts.iter().all(|a| a.sub.is_empty()) {
                return self.0.alts.len().into();
            }
            self.0
                .alts
                .iter()
                .map(|a| a.sub.iter().map(Self::count).product::<BigUint>())
                .sum()
        })
    }
    fn weights(&self) -> &[Probability] {
        self.0.weights.get_or_init(|| {
            let p = Probability::new(BigUint::one(), self.0.n.into());
            self.0
                .alts
                .iter()
                .map(|a| a.sub.iter().fold(p.clone(), |w, c| w * c.mass()))
                .collect()
        })
    }
    pub fn mass(&self) -> &Probability {
        self.0.mass.get_or_init(|| {
            if self.0.alts.iter().all(|a| a.sub.is_empty()) {
                Probability::new(self.0.alts.len().into(), self.0.n.into())
            } else {
                self.weights().iter().sum()
            }
        })
    }
    pub fn has(&self, p: &Trace) -> bool {
        self.0.alts.iter().any(|a| {
            a.row == p.row
                && a.sub.len() == p.children.len()
                && a.sub.iter().zip(&p.children).all(|(c, q)| c.has(q))
        })
    }
    pub fn first(&self) -> Option<Trace> {
        let a = self.0.alts.first()?;
        Some(Trace {
            row: a.row,
            children: a.sub.iter().map(|c| c.first().unwrap()).collect(),
        })
    }
    /// Mixed-radix random access without visiting any of the preceding derivations.
    pub fn at(&self, rank: &BigUint) -> Option<Trace> {
        if rank.is_zero() {
            return self.first();
        }
        let mut k = rank.clone();
        for a in &self.0.alts {
            let n = a.sub.iter().map(Self::count).product::<BigUint>();
            if k < n {
                let mut children = Vec::with_capacity(a.sub.len());
                for child in a.sub.iter().rev() {
                    let (q, r) = k.div_rem(child.count());
                    children.push(child.at(&r)?);
                    k = q;
                }
                children.reverse();
                return Some(Trace {
                    row: a.row,
                    children,
                });
            }
            k -= n;
        }
        None
    }
    /// Draw with exactly the rational posterior and the same rejection steps as Python 0.3.
    pub fn sample(&self, rng: &mut PyRandom) -> Option<Trace> {
        let alts = &self.0.alts;
        let index = if alts.is_empty() {
            return None;
        } else if alts.len() == 1 {
            0
        } else if alts.iter().all(|a| a.sub.is_empty()) {
            rng.below(alts.len())
        } else {
            let w = self.weights();
            let d = w.iter().fold(BigUint::one(), |d, p| d.lcm(p.denom()));
            let m = self.mass();
            let mut r = rng.big_below(&((&d / m.denom()) * m.numer()));
            w.iter()
                .position(|p| {
                    let step = (&d / p.denom()) * p.numer();
                    if r < step {
                        true
                    } else {
                        r -= step;
                        false
                    }
                })
                .expect("Weights sum to total mass")
        };
        let a = &alts[index];
        Some(Trace {
            row: a.row,
            children: a.sub.iter().map(|c| c.sample(rng).unwrap()).collect(),
        })
    }
    pub fn size(&self) -> (usize, usize) {
        fn run(t: &Forest, seen: &mut HashSet<*const Node>) -> usize {
            if !seen.insert(Rc::as_ptr(&t.0)) {
                return 0;
            }
            t.0.alts.len()
                + t.0
                    .alts
                    .iter()
                    .flat_map(|a| &a.sub)
                    .map(|c| run(c, seen))
                    .sum::<usize>()
        }
        let mut s = HashSet::new();
        let n = run(self, &mut s);
        (s.len(), n)
    }
    pub(crate) fn meet(&self, b: &Self) -> Self {
        if Rc::ptr_eq(&self.0, &b.0) {
            return self.clone();
        }
        debug_assert_eq!(self.0.table, b.0.table);
        let mut out = vec![];
        // Both operands live through this invocation. Pointer keys identify
        // actual shared subtrees, never just equal spellings or equal row IDs.
        // Neither key nor result survives the call except via returned branches.
        let mut reuse = HashMap::new();
        let multi = self.0.alts.len() > 1 && b.0.alts.len() > 1;
        let mut combine = |a: &Branch, b: &Branch| {
            if a.row != b.row {
                return;
            }
            let mut sub = Vec::with_capacity(a.sub.len());
            for (x, y) in a.sub.iter().zip(&b.sub) {
                let both = if multi && Rc::strong_count(&x.0) > 1 && Rc::strong_count(&y.0) > 1 {
                    reuse
                        .entry((Rc::as_ptr(&x.0), Rc::as_ptr(&y.0)))
                        .or_insert_with(|| x.meet(y))
                        .clone()
                } else {
                    x.meet(y)
                };
                if both.is_empty() {
                    return;
                }
                sub.push(both)
            }
            out.push(Branch { row: a.row, sub })
        };
        if b.0.alts.len().saturating_mul(self.0.alts.len()) < 1024 {
            for a in &self.0.alts {
                for r in &b.0.alts {
                    combine(a, r)
                }
            }
        } else {
            let mut map = HashMap::<usize, Vec<&Branch>>::new();
            for r in &b.0.alts {
                map.entry(r.row).or_default().push(r)
            }
            for a in &self.0.alts {
                if let Some(right) = map.get(&a.row) {
                    for r in right {
                        combine(a, r)
                    }
                }
            }
        }
        Self::new(self.0.table, self.0.n, out)
    }
}

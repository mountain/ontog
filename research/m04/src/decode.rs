//! Appendix B. One cursor per proof. Never expand the RPN tree.
use super::*;
use ontog_m03::{Instruction, Instructions};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Cursor {
    initialized: bool,
    end: usize,
    part: usize,
    byte: usize,
    offset: usize,
    can_save: bool,
    // Present only when the previous instruction was a read.
    alias_root: Option<usize>,
    // One-based local slot -> ordinal in the request's saved-results table.
    slots: Vec<usize>,
}
impl Cursor {
    fn letter(&mut self, script: &[String]) -> Option<u8> {
        while let Some(part) = script.get(self.part) {
            if let Some(&b) = part.as_bytes().get(self.byte) {
                self.byte += 1;
                self.offset += 1;
                return Some(b);
            }
            self.part += 1;
            self.byte = 0;
        }
        None
    }
}
pub(super) struct Reader<'a> {
    plan: &'a Plan,
    pub saves: Table,
    pub reads: Table,
    pub headers: usize,
    pub letters: usize,
    pub failure_offset: Option<usize>,
    pub header_error: Option<String>,
}
impl<'a> Reader<'a> {
    pub fn new(plan: &'a Plan) -> Self {
        Self {
            plan,
            saves: plan.saved.clone(),
            reads: plan.reads.clone(),
            headers: 0,
            letters: 0,
            failure_offset: None,
            header_error: None,
        }
    }
    fn reject(&mut self, c: &Cursor, reason: &'static str) -> Instruction<'static> {
        self.failure_offset = Some(c.offset);
        Instruction::Reject(reason)
    }
}

impl Instructions for Reader<'_> {
    type State = Cursor;
    fn next<'a>(
        &mut self,
        base: &'a Base,
        p: Position<'a>,
        c: &mut Cursor,
    ) -> Result<Instruction<'a>> {
        use Instruction::*;
        if p.script.first().map(String::as_str) != Some("(") {
            return Ok(p.script.get(p.step - 1).map_or(End, |s| Label(s)));
        }
        let mandatory = base.applications().mandatory(p.goal)?;
        if !c.initialized {
            let Some(end) = p.script.iter().position(|w| w == ")") else {
                return Ok(Reject("missing-close"));
            };
            let required = mandatory
                .iter()
                .map(String::as_str)
                .collect::<BTreeSet<_>>();
            // Even an unused label must be visible at this theorem's declaration.
            for label in &p.script[1..end] {
                self.headers += 1;
                let r = base.resolution(p.goal, 0, label)?;
                let failure = match r[8].as_str() {
                    "push" | "apply" | "verify" if required.contains(label.as_str()) => {
                        Some("mandatory-label")
                    }
                    "push" | "apply" | "verify" => None,
                    "inactive-hypothesis" => Some("inactive-hypothesis"),
                    "self-reference" => Some("self-reference"),
                    "forward-reference" => Some("forward-reference"),
                    "hidden-assertion" => Some("hidden-assertion"),
                    _ => Some("unknown-label"),
                };
                if let Some(why) = failure {
                    self.header_error = Some(label.clone());
                    return Ok(Reject(why));
                }
            }
            c.end = end;
            c.part = end + 1;
            c.initialized = true;
        }
        let labels = mandatory.len() + c.end - 1;
        let mut prefix = 0usize;
        loop {
            let Some(b) = c.letter(p.script) else {
                return Ok(if prefix > 0 {
                    self.reject(c, "incomplete-index")
                } else {
                    End
                });
            };
            self.letters += 1;
            let bound = labels + c.slots.len();
            match b {
                b'Z' if c.can_save && p.top.is_some() => {
                    let slot = c.slots.len() + 1;
                    let root = c.alias_root.unwrap_or(p.top.unwrap());
                    let record = self.plan.save(base, p, slot, c.offset, root)?;
                    c.slots.push(self.saves.rows.len());
                    self.saves.rows.push(record);
                    c.can_save = false;
                }
                b'U'..=b'Y' => {
                    c.can_save = false;
                    let Some(x) = prefix
                        .checked_mul(5)
                        .and_then(|y| y.checked_add((b - b'U' + 1) as usize))
                    else {
                        return Ok(self.reject(c, "unknown-index"));
                    };
                    // The shortest terminating suffix adds one more to 20*x.
                    if x > bound.saturating_sub(1) / 20 {
                        return Ok(self.reject(c, "unknown-index"));
                    }
                    prefix = x;
                }
                b'A'..=b'T' => {
                    let Some(n) = prefix
                        .checked_mul(20)
                        .and_then(|x| x.checked_add((b - b'A' + 1) as usize))
                        .filter(|&n| n <= bound)
                    else {
                        return Ok(self.reject(c, "unknown-index"));
                    };
                    c.can_save = true;
                    c.alias_root = None;
                    if n <= mandatory.len() {
                        return Ok(Label(&mandatory[n - 1]));
                    }
                    if n <= labels {
                        return Ok(Label(&p.script[n - mandatory.len()]));
                    }
                    let slot = n - labels;
                    let saved = &self.saves.rows[c.slots[slot - 1]];
                    let (record, producer, root) =
                        self.plan.read(base, p, slot, c.offset, saved)?;
                    self.reads.rows.push(record);
                    c.alias_root = Some(root);
                    return Ok(Recall { slot, producer });
                }
                _ => return Ok(self.reject(c, "bad-character")),
            }
        }
    }
}

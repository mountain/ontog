# Sources and scopes

[English study](../../README.md) · [中文研究记录](../../README.zh-CN.md)

The [policy](data/policy.relation) assigns a lifetime and an operation to each
label kind. The [plan](data/visibility-plan.schemeta) uses L1 natural joins.
The caller supplies three small relations per reference.

| Input | Contents |
|---|---|
| `candidate` | The declaration indexed by label, with its marker and defining block |
| `preceding` | The label when its ordinal is strictly below the theorem's ordinal |
| `extent` | The defining block with `database`, and also with `block` when it encloses the theorem |

An empty result rejects the reference. More than one match is a configuration error.
The host rejects answers that change the referenced identity, fabricate a
witness, make a hypothesis global, or skip verification of a theorem.
Policy can narrow an extent. The shipped policy implements the Metamath profile.

Two additional joins can run on an already returned report. `origins` joins
each successful instruction to its own reference by theorem, step and label.
`support` joins the dependency edges to these origins by producer node.
The roles `argument` and `proof` distinguish an actual input from the proof of
a reused theorem. Node IDs are local to one report. The report is data for
inspection, never a trusted input to the verifier.

The Rust reader supplies ordered statement numbers, matching block boundaries
and declaration lookup. It also schedules proof frames. The tables do not
encode a parser, an unrestricted fixpoint operation, or a certificate checker.

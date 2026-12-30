# W1 · Who receives the easier case?

The [snapshot log](data/ward/ward-snapshots.relation) follows one pair of surgeons at the same hospital through the day and night shifts of December 29. The [exporter](examples/export_w1.rs) replays it against the real [W1 board](../w1/SCOPES.md) twice, once in each prompt language. It checks equality before writing the [selected columns](data/ward/ward-exports.relation) as ordinary WD1 relations. Each snapshot gets its own scene key so successive revisions of a shift remain distinguishable.

The [L1 plan](data/ward/ward-plan.schemeta) begins with W1's feasible paired allocations, names, hard-case holders, effective roster and active preference. W1 supplies scope resolution, cover priority and the skill comparison. L1 independently checks all effective assignments, removes violating worlds, then checks for a better feasible alternative. For this two-person prompt and its one easy and one hard case, an active skill preference disfavours assigning the easy case to the stronger surgeon. A lone feasible world still wins. The [disfavoured relation](data/ward/ward-disfavoured.relation) belongs to this example. It makes no claim about clinical practice.

The extensional oracle `ward-truth` comes from W1's answer sets. It is never an input to `ward-answers`. The [checks](tests/ward.rs) compare both the rows and all twenty person/snapshot membership queries to independent expectations. The ten finite snapshots test the set operations over exported inputs. W1's live invalidation machinery remains a separate experiment.

| Snapshot | Edit or policy | Easier case |
|---|---|---|
| day | Skill preference | Li |
| day-cover | Li takes the hard case | Zhang |
| day-restored | Remove cover | Li |
| night | Rotation, no roster | Zhang, Li |
| night-regular | Zhang on hard duty | Li |
| night-cover | Li covers for Zhang | Zhang |
| night-conflict | A conflicting cover names Zhang | No feasible assignment |
| night-repaired | Remove conflicting cover | Zhang |
| night-restored | Remove Li's cover | Li |
| night-open | Remove regular duty | Zhang, Li |

Intersecting the derived answers with the snapshots naming Li returns six pairs. Projecting onto people preserves eleven answer occurrences, six for Li and five for Zhang. Taking distinct members gives two people in first-seen order. An explicit draw from the occurrence stream samples these pairs with equal weight. W1 retains both admissible answers in a tie.

## W1 · 谁拿到容易的病例？

[修订记录](data/ward/ward-snapshots.relation)跟踪同一家医院、同一对医生在 12 月 29 日白班和夜班的排班变化。[导出程序](examples/export_w1.rs)在原有 [W1 实现](../w1/SCOPES.zh-CN.md)上分别解析中英文题面并重放，确认两组结果逐行一致后，才把[指定列](data/ward/ward-exports.relation)写成普通 WD1 关系。每次修订都用单独的场景标识，避免把同一班次的不同版本混起来。

W1 提供比较结果、可行的双人分配、姓名、各分配中难例的承担者、实际生效的排班和偏好的启用状态。班次范围和替班优先级仍由 W1 处理。[L1 求解计划](data/ward/ward-plan.schemeta)检查每一条有效排班，排除违反要求的分配，再判断是否存在更好的可行分配。两人各领一例，一难一易。能力偏好启用时，如果有更合意的可行分配，就排除较强者拿易例的方案。只剩一种可行分配时，它仍然当选。[这条偏好](data/ward/ward-disfavoured.relation)只用于例题。

白班依次为小李、小张、小李。夜班先是两人并列，正式排班后易例给小李，小李替班接难例后易例给小张。再加一条矛盾的替班记录，就没有可行分配。逆序删除这三条记录，答案依次恢复为小张、小李、两人并列。

外延对照 `ward-truth` 取自 W1 的候选答案，内涵计划 `ward-answers` 全程不引用它。[测试](tests/ward.rs)另用手工预期检查十个快照的行序与二十次成员判断。求交保留小李取得易例的六条记录。投影到人名有十一项，小李六次，小张五次，去重后为两人。显式抽样按这十一项等权抽取。并列状态下，W1 始终保留两个候选人。本轮验证的是快照上的集合运算，实时撤回和恢复由 W1 单独验证。

## Live inputs / 实时输入

The live [acceptance test](tests/ward.rs) passes five typed relations from each newly parsed W1 board into `evaluate`. It withholds the answers. The disfavoured rank depends on whether the clue asks about the easier or the harder case. The W1 generator supplies raw proposals and the W1 parser rejects identical participants. L1 accepts a singleton answer. For 1,000 seeds, 1,907 proposals give the same first accepted prompt, attempt count, answer, full random state and next proposal as the original W1 generator.

[实时验收](tests/ward.rs)对每个新题面，从 W1 查询对象借入五张带类型的关系，扣留原答案。问易例和问难例时，偏好排除的能力等级相反。原生成器负责原始提案，解析器排除同名的两个人，L1 在答案唯一时接受。1,000 个种子、1,907 个提案中，首次接受的题面、尝试次数、答案、完整随机数状态及下一次提案均与原 W1 一致。

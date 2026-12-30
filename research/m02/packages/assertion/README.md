# A single assertion application

The application supplies the assertion registry, ordered hypotheses, mandatory
variable declarations, local context and expressions. This package supplies
[marker readings](data/markers.schemeta), [stages](data/steps.schemeta) and a
[finite relation plan](data/application-plan.schemeta). All are WD1 records.

- `mandatory` intersects the ordered floating declarations with the typed
  slots of the assertion and its essential hypotheses, keeping declaration ranks.
- `mandatory-pairs` projects a distinct-variable group onto the required
  formals. The reader requests its unordered pairs one by one.
- `assignments` joins parameters to stack entries on their mandatory position.
  It projects a typed substitution map, with no search by type or value.
- `mismatch` looks for an instantiated essential expression absent from the
  singleton actual input. Equality compares the complete canonical sequence.

The reader accepts either order for the two checks. Move the two complete
records in `steps.schemeta` to change which counterexample is reported first.
Binding must come first and conclusion last. The library is experimental.
A trusted deployment selects these policies and defines each assertion.
Untrusted proof data cannot specify their own transitions or acceptance tests.

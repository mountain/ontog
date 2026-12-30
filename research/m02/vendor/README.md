# External proof verifiers

Both verifiers receive the same complete, uncompressed Metamath database
for a given probe. They share historical code. We use the two versions to
test the same rule application and to expose differences in interpretation.
Neither verifier is a dependency of the Rust engine.

## ProofScaffold

The primary reference is the Python script in the public
[ProofScaffold repository](https://github.com/epistemic-frontier/proof-scaffold/blob/ae2bae2f984caf35765040ba9801d632e18b5109/src/skfd/verifier/mmverify.py).
The [project metadata](https://github.com/epistemic-frontier/proof-scaffold/blob/ae2bae2f984caf35765040ba9801d632e18b5109/pyproject.toml)
identifies version 0.3.1, Python 3.11+ and GPL-2.0-only. Its source and
[license](https://github.com/epistemic-frontier/proof-scaffold/blob/ae2bae2f984caf35765040ba9801d632e18b5109/LICENSE)
remain in the upstream repository. The OntoG distribution omits this script.

| Property | Pin |
| --- | --- |
| Commit | `ae2bae2f984caf35765040ba9801d632e18b5109` |
| Path | `src/skfd/verifier/mmverify.py` |
| Git blob | `121abbcb1057fe7ce01b1d419425ed80cc902a9b` |
| SHA-256 | `65c0e68edf5d5c46043599c0794be44a48f7143dff9da82f05e4cabe6ede93e5` |

## Earlier mmverify.py

The secondary reference is the [MIT-licensed copy in M0.1](../../m01/vendor/mmverify/README.md),
from david-a-wheeler/mmverify.py at `63a2aa3815cd5bf67892dbfc7f2048cbb177524c`.
Its SHA-256 is `a1586636b9f3b8378932e129a1a8299dab8ad39098eca22480583947d1f644b8`.

## Offline replay

Run these commands from `research/m02` after building and staging the Rust
examples. Supply the file from a local checkout of the pinned ProofScaffold
commit. The driver verifies the file digests before running either script.

```sh
verifier=/path/to/proof-scaffold/src/skfd/verifier/mmverify.py
python3 -B bench/oracle.py --check --proof-scaffold "$verifier"
```

With only the files in this repository, `python3 -B bench/oracle.py --check`
reruns Rust and the bundled verifier. It checks the recorded ProofScaffold
outcomes against explicit expectations and compares the entire report.
Generating a report always requires the external file.

The report separates 15 shared cases from three differential cases.
For each database concatenate `prelude` and `proof`, using the row's
`prelude` when present. In `mixed` and `mixed-grouped`, ProofScaffold
retains declaration order across floating and essential hypotheses. The
earlier verifier groups floating hypotheses first. In `both`, the same
application violates a distinct-variable restriction and an essential
hypothesis. ProofScaffold reports the former first and the earlier verifier
reports the latter. The runner treats an unrelated error as a test failure.

# mmverify.py

This is an unmodified copy of [mmverify.py](https://github.com/david-a-wheeler/mmverify.py/tree/63a2aa3815cd5bf67892dbfc7f2048cbb177524c)
at commit `63a2aa3815cd5bf67892dbfc7f2048cbb177524c`. Copyright
Raph Levien, David A. Wheeler, and the mmverify.py contributors.
See [LICENSE](LICENSE) for the MIT license.

| File | Git blob |
| --- | --- |
| [mmverify.py](mmverify.py) | `08d12c649f350749994ea6ccecf49af0d741bc51` |
| [LICENSE](LICENSE) | `d952db73f9dd8c6cf0babbf9210ad62aeeddd6ff` |

[oracle.py](../../bench/oracle.py) runs this verifier offline with Python
3.10 or newer. Each test uses its own tiny Metamath database and an
uncompressed proof. The shared prelude declares all floating hypotheses
before any assertion. No external database, include file or Python package
is required. OntoG has no runtime dependency on the verifier.

"""Self-tests for the independent test oracle, including deliberate mutations."""

import tempfile
import unittest
from pathlib import Path

from oracle import DIV, PRIME, audit


class WorldTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.data = Path(tmp.name)
        self.d = self.data / "divisibility.relation"
        self.p = self.data / "primality.relation"

    def put(self, path, header, records):
        body = "\n\n".join("\n".join(row) for row in records)
        text = f"\ufeff# Test\n{header}\n\n{body}\n"
        path.write_bytes(text.replace("\n", "\r\n").encode("utf8"))

    def fixture(self, high):
        # Toy input uses plain remainders and divisor counting, independent of
        # the oracle's marking of multiples and sieve of Eratosthenes.
        entries = []
        flags = []
        for n in range(1, high + 1):
            hits = 0
            for d in range(1, n + 1):
                divides = n % d == 0
                hits += divides
                entries.append((str(n), str(d), str(divides).lower()))
            flags.append((str(n), str(hits == 2).lower()))
        self.put(self.d, DIV, entries)
        self.put(self.p, PRIME, flags)

    def test_queries_and_boundaries(self):
        for n, largest in [(1, None), (2, 2), (4, 3), (49, 47), (97, 97), (100, 97), (360, 97)]:
            with self.subTest(n=n):
                self.fixture(n)
                result = audit(self.data, n)
                self.assertEqual(result["greatest_prime"]["value"], largest)
        self.assertEqual(result["divisors"]["values"], [
            1, 2, 3, 4, 5, 6, 8, 9, 10, 12, 15, 18, 20, 24,
            30, 36, 40, 45, 60, 72, 90, 120, 180, 360,
        ])
        self.assertEqual(result["divisibility_rows"], 64980)
        self.assertEqual(result["primality_true"], 72)

    def test_bad_data(self):
        for file, old, new, reason in [
            (self.p, "1\nfalse", "1\ntrue", "incorrect primality"),
            (self.p, "4\nfalse", "", "missing primality"),
            (self.p, "3\ntrue", "3\ntrue\n\n3\ntrue", "duplicate primality"),
            (self.p, "4\nfalse", "4\nFalse", "true or false"),
            (self.p, "4\nfalse", "04\nfalse", "canonical"),
            (self.d, "3\n2\nfalse", "", "missing divisibility"),
            (self.d, "4\n2\ntrue", "4\n2\nfalse", "incorrect divisibility"),
            (self.d, "2\n2\ntrue", "2\n1\ntrue", "duplicate divisibility"),
            (self.d, "3\n2\nfalse", "3\n4\nfalse", "outside domain"),
            (self.d, "3\n2\nfalse", "3\n2", "expected 3 fields"),
            (self.d, "{integer:d}", "{integer:q}", "expected header"),
        ]:
            with self.subTest(reason=reason):
                self.fixture(4)
                file.write_text(file.read_text(encoding="utf8").replace(old, new), encoding="utf8")
                with self.assertRaisesRegex(ValueError, reason):
                    audit(self.data, 4)

    def test_nonpositive(self):
        with self.assertRaisesRegex(ValueError, "positive"):
            audit(self.data, 0)


if __name__ == "__main__":
    unittest.main()

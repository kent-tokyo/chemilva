import json
import unittest
from pathlib import Path

from scripts.release.check_pypi_published import Mismatch, check, provenance_commits

FIXTURE = (Path(__file__).parent / "fixtures" / "pypi-provenance-0.7.1-sdist.json").read_text()
# The commit that 0.7.1 was published from (from the certificate in the fixture).
KNOWN = next(iter(provenance_commits(FIXTURE)))
OTHER = "b" * 40
FILES = json.dumps({"urls": [{"filename": "chemilva-0.7.1.tar.gz"}]})


def registry(listing=(200, FILES), provenance=(200, FIXTURE)):
    def get(url):
        return provenance if "/integrity/" in url else listing
    return get


class CheckTests(unittest.TestCase):
    def test_the_fixture_names_one_commit(self):
        self.assertRegex(KNOWN, r"^[0-9a-f]{40}$")

    def test_nothing_published_is_fine(self):
        self.assertEqual(check("0.7.1", OTHER, registry(listing=(404, ""))), [])

    def test_files_from_this_commit_are_fine(self):
        self.assertEqual(check("0.7.1", KNOWN, registry()), ["chemilva-0.7.1.tar.gz"])

    def test_another_commit_fails(self):
        with self.assertRaises(Mismatch):
            check("0.7.1", OTHER, registry())

    def test_no_attestation_fails(self):
        with self.assertRaises(Mismatch):
            check("0.7.1", KNOWN, registry(provenance=(404, "")))

    def test_registry_errors_fail(self):
        with self.assertRaises(Mismatch):
            check("0.7.1", KNOWN, registry(listing=(503, "")))


if __name__ == "__main__":
    unittest.main()

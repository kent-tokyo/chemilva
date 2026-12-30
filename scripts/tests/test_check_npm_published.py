import unittest

from scripts.release.check_npm_published import PublishedMismatch, already_published

NAME, VERSION = "@kent-tokyo/chemilva", "1.2.3"
HERE, OTHER = "a" * 40, "b" * 40


def view(code, out):
    return lambda spec: (code, out)


class AlreadyPublishedTests(unittest.TestCase):
    def test_same_commit_is_skipped(self):
        out = f'{{"version": "{VERSION}", "gitHead": "{HERE}"}}'
        self.assertTrue(already_published(NAME, VERSION, HERE, view(0, out)))

    def test_missing_version_is_published(self):
        out = '{"error": {"code": "E404"}}'
        self.assertFalse(already_published(NAME, VERSION, HERE, view(1, out)))

    def test_other_commit_fails(self):
        out = f'{{"version": "{VERSION}", "gitHead": "{OTHER}"}}'
        with self.assertRaises(PublishedMismatch):
            already_published(NAME, VERSION, HERE, view(0, out))

    def test_unrecorded_commit_fails(self):
        out = f'{{"version": "{VERSION}"}}'
        with self.assertRaises(PublishedMismatch):
            already_published(NAME, VERSION, HERE, view(0, out))

    def test_bare_version_answer_means_no_recorded_commit(self):
        with self.assertRaises(PublishedMismatch) as caught:
            already_published(NAME, VERSION, HERE, view(0, f'"{VERSION}"'))
        self.assertIn("unrecorded", str(caught.exception))

    def test_registry_errors_fail(self):
        for code, out in [(1, '{"error": {"code": "E500"}}'), (1, "not json"), (0, "[]")]:
            with self.assertRaises(PublishedMismatch):
                already_published(NAME, VERSION, HERE, view(code, out))


if __name__ == "__main__":
    unittest.main()

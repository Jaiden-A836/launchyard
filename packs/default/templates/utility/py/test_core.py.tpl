"""Checks of the job and the reports of @@title@@."""

import tempfile
import unittest
from pathlib import Path

from @@snake@@ import core
from @@snake@@.__main__ import main, smoke


class CoreTests(unittest.TestCase):
    def setUp(self):
        self.parent = tempfile.TemporaryDirectory()
        self.addCleanup(self.parent.cleanup)
        self.folder = core.create_demo(self.parent.name)

    def names(self):
        return sorted(str(p.relative_to(self.folder)) for p in self.folder.rglob("*") if p.is_file())

    def test_preview_changes_nothing(self):
        before = self.names()
        report = core.run(self.folder, core.Options())
        self.assertGreater(report.scanned, 0)
        self.assertEqual(self.names(), before)
        self.assertEqual(report.applied, 0)

    def test_render_describes_the_run(self):
        text = core.render(core.run(self.folder, core.Options()))
        self.assertTrue(text.strip())

    def test_apply_never_loses_a_file(self):
        before = len(self.names())
        core.run(self.folder, core.Options(apply=True))
        self.assertEqual(len(self.names()), before)

    def test_missing_folder_is_reported(self):
        with self.assertRaises(NotADirectoryError):
            core.run(Path(self.parent.name) / "nope", core.Options())

    def test_smoke_and_cli(self):
        self.assertEqual(smoke()["project"], "@@slug@@")
        self.assertEqual(main([str(self.folder)]), 0)
        self.assertEqual(main([str(Path(self.parent.name) / "nope")]), 1)


if __name__ == "__main__":
    unittest.main()

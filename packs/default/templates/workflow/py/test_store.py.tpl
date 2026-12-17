"""Checks of the list, the storage format and the query of @@title@@."""

import tempfile
import unittest

from @@snake@@ import store as data
from @@snake@@.__main__ import main, smoke


class StoreTests(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.store = data.Store(self.folder.name)

    def test_add_and_reload(self):
        item = self.store.add("write the docs", "work", data.MAX_PRIORITY)
        again = self.store.load()
        self.assertEqual([(i.id, i.title, i.tag, i.priority) for i in again], [(item.id, "write the docs", "work", data.MAX_PRIORITY)])

    def test_awkward_text_survives_a_round_trip(self):
        for title in ('quotes " and \\ slashes', "pipes | and\ttabs", "unicode caf\u00e9 \u2713"):
            self.store.add(title, "a|b")
        titles = [i.title for i in self.store.load()]
        self.assertEqual(titles, [data.clean(t, data.TITLE_MAX) for t in ('quotes " and \\ slashes', "pipes | and\ttabs", "unicode caf\u00e9 \u2713")])

    def test_invalid_input_is_rejected(self):
        with self.assertRaises(data.StoreError):
            self.store.add("   ")
        with self.assertRaises(data.StoreError):
            self.store.add("too much", "", data.MAX_PRIORITY + 1)

    def test_remove_and_unique_numbers(self):
        first = self.store.add("one")
        second = self.store.add("two")
        self.assertTrue(self.store.remove(first.id))
        self.assertFalse(self.store.remove(first.id))
        self.assertGreater(self.store.add("three").id, second.id)

    def test_damaged_file_is_reported(self):
        self.store.add("fine")
        self.store.path.write_text("not a record\n", encoding="utf-8")
        with self.assertRaises(data.StoreError):
            self.store.load()

    def test_query_finds_the_entry(self):
        self.store.add("smoke item", "smoke", 1)
        self.assertEqual(len(self.store.find(data.SMOKE_ARG)), 1)

    def test_command_line(self):
        base = ["--data", self.folder.name]
        self.assertEqual(main([*base, "add", "from the terminal"]), 0)
        self.assertEqual(main([*base, "list"]), 0)
        self.assertEqual(main([*base, "remove", "99"]), 1)
        self.assertEqual(smoke()["project"], "@@slug@@")


if __name__ == "__main__":
    unittest.main()

import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

root = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("catalogs", root / "scripts/locales.py")
catalogs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(catalogs)


class Languages(unittest.TestCase):
    def setUp(self):
        catalogs.root = root
        self.original = catalogs.load()
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        catalogs.root = Path(temp.name)
        self.directory = catalogs.root / "locales"
        self.directory.mkdir()
        for code, data in self.original.items():
            (self.directory / f"{code}.json").write_text(json.dumps(data))

    def test_auto_discovery(self):
        new = dict(self.original["en"], name="Test")
        (self.directory / "zz.json").write_text(json.dumps(new))
        self.assertEqual(catalogs.load()["zz"], new)

    def test_bad_translation(self):
        for bad in [" ", None, "escape\x1b", "bidi\u202e"]:
            new = dict(self.original["fi"], name=bad)
            (self.directory / "fi.json").write_text(json.dumps(new))
            with self.assertRaises(ValueError):
                catalogs.load()

    def test_keys(self):
        for bad in ['{"name":"a","name":"b"}', '{}']:
            (self.directory / "de.json").write_text(bad)
            with self.assertRaises(ValueError):
                catalogs.load()


if __name__ == "__main__":
    unittest.main()

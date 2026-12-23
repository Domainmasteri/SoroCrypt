import sys
import unittest
from dataclasses import replace
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from update_policy import VerifiedCandidate, eligible, version


class Policy(unittest.TestCase):
    def setUp(self):
        self.base = dict(target="android-arm64-v8a", channel="alpha", installed="0.2.0-alpha",
                         highest_seen="0.2.0-alpha.2", signer="test", installed_code=2)
        self.candidate = VerifiedCandidate("android-arm64-v8a", "apk", "0.2.0-alpha.10",
                                           "alpha", "fi.sorola.sorocrypt", "test", 3)

    def test_numeric(self):
        self.assertTrue(eligible(self.candidate, **self.base))
        self.assertGreater(version("0.2.0"), version("0.2.0-beta.3"))

    def test_rejections(self):
        for data in [dict(release=v) for v in ("0.1.0-alpha", "0.2.0-alpha.2", "0.2.0",
                                                "0.2.0-beta", "0.3.0-alpha.01", "../a")] + [
            dict(version_code=2), dict(kind="msi"), dict(signer="other"),
            dict(identifier="other"), dict(target="android-x86_64"), dict(channel="stable")
        ]:
            with self.subTest(data=data):
                self.assertFalse(eligible(replace(self.candidate, **data), **self.base))

    def test_desktop(self):
        self.base.update(target="linux-x86_64", channel="stable")
        self.assertTrue(eligible(replace(self.candidate, target="linux-x86_64", release="0.2.0",
                                         channel="stable", kind="AppImage"), **self.base))


if __name__ == "__main__":
    unittest.main()

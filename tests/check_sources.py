"""Cross-client resource and project checks with no network or native SDK."""
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import tomllib
import unittest
from xml.etree import ElementTree

root = Path(__file__).resolve().parents[1]
android = root / 'apps/android/app'
desktop = root / 'apps/desktop'


class Index(HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = []
        self.labels = set()

    def handle_starttag(self, tag, attrs):
        values = dict(attrs)
        if 'id' in values:
            self.ids.append(values['id'])
        for key in ('data-op', 'data-t'):
            if key in values:
                self.labels.add(values[key])


class Sources(unittest.TestCase):
    def test_selectors_and_messages(self):
        index = Index()
        index.feed((desktop / 'src/index.html').read_text())
        self.assertEqual(len(index.ids), len(set(index.ids)))
        source = (desktop / 'src/app.ts').read_text()
        ids = set(re.findall(r'\b(?:get|input|text)\("([^"]+)"', source))
        self.assertFalse(ids - set(index.ids), ids - set(index.ids))
        kotlin = (android / 'src/main/java/fi/sorola/sorocrypt/MainActivity.kt').read_text()
        labels = index.labels | set(re.findall(r'\b(?:t|toggle|action|status)\("([A-Za-z-]+)"', source + kotlin))
        labels.update(re.findall(r'status\s*=\s*"([A-Za-z-]+)"', kotlin))
        english = json.loads((root / 'locales/en.json').read_text())
        self.assertFalse(labels - english.keys(), labels - english.keys())

    def test_android_permissions(self):
        app = ElementTree.parse(android / 'src/main/AndroidManifest.xml')
        self.assertEqual({p.get('{http://schemas.android.com/apk/res/android}name') for p in app.getroot() if p.tag.startswith('uses-permission')}, {'android.permission.USE_BIOMETRIC'})
        self.assertEqual(app.find('application').get('{http://schemas.android.com/apk/res/android}allowBackup'), 'false')

    def test_version(self):
        version = tomllib.loads((root / 'Cargo.toml').read_text())['workspace']['package']['version']
        self.assertEqual(json.loads((desktop/'package.json').read_text())['version'], version)
        self.assertEqual(json.loads((desktop/'src-tauri/tauri.conf.json').read_text())['version'], version)
        self.assertIn('versionName = "' + version + '"', (android/'build.gradle.kts').read_text())
        self.assertFalse(any((root/'.github/workflows').glob('*.y*ml')))


if __name__ == '__main__':
    unittest.main()

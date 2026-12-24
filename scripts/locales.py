"""Validate all embedded UI messages. No package installation required."""
import json
import re
import sys
import unicodedata
from pathlib import Path

root = Path(__file__).resolve().parents[1]


def unique(pairs):
    values = {}
    for key, value in pairs:
        if key in values:
            raise ValueError(f"duplicate key: {key}")
        values[key] = value
    return values


def load():
    languages = {}
    for path in sorted((root / "locales").glob("*.json")):
        code = path.stem
        if not re.fullmatch("[a-z]{2,3}", code):
            raise ValueError(f"Expected lowercase language code: {path}")
        messages = json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique)
        for key, value in messages.items():
            if not isinstance(value, str) or not value.strip() or any(
                unicodedata.category(c) in {"Cc", "Cf"} for c in value
            ):
                raise ValueError(f"{code}: invalid text for {key}")
        languages[code] = messages
    if not {"de", "en", "es", "fi", "sv"} <= languages.keys():
        raise ValueError("Missing required language")
    expected = languages["en"].keys()
    for code, messages in languages.items():
        diff = expected ^ messages.keys()
        if diff:
            raise ValueError(f"{code}: keys differ from en: {sorted(diff)}")
    return languages


if __name__ == "__main__":
    catalogs = load()
    print(f"{len(catalogs)} languages, {len(catalogs['en'])} messages each")
    if "--build" in sys.argv:
        app = root / "apps/desktop"
        dist = app / "dist"
        dist.mkdir(exist_ok=True)
        for name in ("index.html", "style.css"):
            (dist / name).write_bytes((app / "src" / name).read_bytes())
        (dist / "locales.json").write_text(json.dumps(catalogs), encoding="utf-8")
        from pdf_assets import bundle
        bundle(dist / "pdfjs")

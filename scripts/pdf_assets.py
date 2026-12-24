"""Check the upstream npm integrity before copying the browser-only PDF.js files."""
from pathlib import Path
import base64
import hashlib
import sys
import tarfile

PACKAGE = Path(__file__).resolve().parents[1] / '.cache/pdfjs-dist-6.5.438.tgz'
INTEGRITY = 'vg8Pw1x+AFKy4AMDvhuWl5cOYV8d698UoEANoFFhc79hqXDnZQqnOXoxw3HG907WHOg1JYOvLhP756boddFxpA=='


def extract(package, dest=None):
    with package.open('rb') as stream:
        if hashlib.sha512(stream.read()).digest() != base64.b64decode(INTEGRITY):
            raise ValueError('PDF.js integrity mismatch')
        stream.seek(0)
        with tarfile.open(fileobj=stream, mode='r:gz') as archive:
            for name in ('LICENSE', 'legacy/build/pdf.mjs', 'legacy/build/pdf.worker.mjs'):
                entry = archive.getmember('package/' + name)
                if not entry.isfile():
                    raise ValueError(name)
                if dest:
                    dest.mkdir(exist_ok=True)
                    (dest / Path(name).name).write_bytes(archive.extractfile(entry).read())


if __name__ == '__main__':
    if sys.argv[1] == '--fetch':
        import urllib.request
        import tempfile
        PACKAGE.parent.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=PACKAGE.parent) as tmp:
            archive = Path(tmp) / PACKAGE.name
            urllib.request.urlretrieve('https://registry.npmjs.org/pdfjs-dist/-/' + PACKAGE.name, archive)
            extract(archive)
            archive.replace(PACKAGE)
    else:
        extract(Path(sys.argv[1]))


def bundle(dest):
    import shutil
    import subprocess
    dest.mkdir(exist_ok=True)
    files = ('pdf', 'pdf.worker')
    if PACKAGE.exists():
        extract(PACKAGE, dest)
        for name in files:
            (dest / (name + '.mjs')).replace(dest / (name + '.js'))
        return
    if sys.platform.startswith("linux") and shutil.which("gresource"):
        for lib in Path('/usr/lib').glob('*/libwebkit2gtk-4.1.so.0'):
            for name in files:
                data = subprocess.check_output(['gresource', 'extract', str(lib),
                                                '/org/webkit/pdfjs/build/' + name + '.mjs'])
                (dest / (name + '.js')).write_bytes(data)
            shutil.copyfile('/usr/share/common-licenses/Apache-2.0', dest / 'LICENSE')
            return
    raise SystemExit('PDF.js unavailable. Run python scripts/pdf_assets.py --fetch first.')

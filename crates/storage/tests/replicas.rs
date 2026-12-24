use sorocrypt_storage::{transfer, Backend, Capabilities, Layout, Local, Revision};
use std::fs;
use std::io::{self, Read};
use std::path::Path;

struct Broken(io::ErrorKind);
impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(self.0.into())
    }
}
struct Fault<'a>(&'a Local, io::ErrorKind);
impl Backend for Fault<'_> {
    fn capabilities(&self) -> Capabilities {
        self.0.capabilities()
    }
    fn revision(&self) -> io::Result<Option<Revision>> {
        self.0.revision()
    }
    fn read_head(&self, r: Revision) -> io::Result<Box<dyn Read>> {
        let reader = self.0.read_head(r)?;
        if self.1 == io::ErrorKind::UnexpectedEof {
            return Ok(Box::new(reader.take(2)));
        }
        Ok(reader)
    }
    fn read_block(&self, id: u128) -> io::Result<Box<dyn Read>> {
        self.0.read_block(id)
    }
    fn create_block(&self, id: u128, sealed: &mut dyn Read) -> io::Result<()> {
        if self.1 == io::ErrorKind::InvalidData {
            return self.0.create_block(id, &mut sealed.take(2));
        }
        self.0.create_block(id, sealed)
    }
    fn publish(&self, expected: Option<Revision>, sealed: &mut dyn Read) -> io::Result<Revision> {
        self.0
            .publish(expected, &mut sealed.take(40).chain(Broken(self.1)))
    }
}
fn stage(
    path: &Path,
    source: &Local,
    previous: Option<Revision>,
) -> io::Result<(Revision, Vec<u128>)> {
    let mut ids = Vec::new();
    if path.is_dir() {
        for file in fs::read_dir(path)? {
            let file = file?;
            if let Ok(id) = u128::from_str_radix(&file.file_name().to_string_lossy(), 16) {
                if source.read_block(id).is_err() {
                    source.create_block(id, &mut fs::File::open(file.path())?)?;
                }
                ids.push(id);
            }
        }
    }
    let head = if path.is_dir() {
        path.join("index")
    } else {
        path.to_owned()
    };
    Ok((source.publish(previous, &mut fs::File::open(head)?)?, ids))
}
#[test]
fn copies_authenticated_snapshots_and_preserves_last_good_version() {
    for layout in [Layout::Single, Layout::Chunked] {
        let dir = tempfile::tempdir().unwrap();
        let p = |s: &str| dir.path().join(s);
        let source = Local::create(&p("source"), layout).unwrap();
        let target = Local::create(&p("dest"), layout).unwrap();
        let live = if layout == Layout::Single {
            p("dest/single.soro")
        } else {
            p("dest")
        };
        let pw = "public fixture";
        let bytes = b"bytes \0\x01\xff";
        fs::write(p("first"), bytes).unwrap();
        sorocrypt_core::create(&p("v"), pw, layout == Layout::Chunked).unwrap();
        sorocrypt_core::import(&p("v"), pw, &p("first")).unwrap();
        let (one, ids) = stage(&p("v"), &source, None).unwrap();
        let old = transfer(&source, one, &ids, &target, None).unwrap();
        fs::write(p("second"), b"second").unwrap();
        sorocrypt_core::import(&p("v"), pw, &p("second")).unwrap();
        let (two, ids) = stage(&p("v"), &source, Some(one)).unwrap();
        for kind in [
            io::ErrorKind::ConnectionReset,
            io::ErrorKind::PermissionDenied,
            io::ErrorKind::StorageFull,
        ] {
            assert_eq!(
                transfer(&source, two, &ids, &Fault(&target, kind), Some(old))
                    .unwrap_err()
                    .kind(),
                kind
            );
            assert_eq!(target.revision().unwrap(), Some(old));
            sorocrypt_core::verify(&live, pw).unwrap();
        }
        let other = Local::open(&p("dest"), layout).unwrap();
        let new = transfer(&source, two, &ids, &other, Some(old)).unwrap();
        assert!(target.publish(Some(old), &mut &b"obsolete"[..]).is_err());
        assert_eq!(target.revision().unwrap(), Some(new));
        assert!(target.read_head(old).is_err());
        sorocrypt_core::export(&live, pw, &p("out")).unwrap();
        assert_eq!(fs::read(p("out/first")).unwrap(), bytes);
        assert_eq!(fs::read(p("out/second")).unwrap(), b"second");
    }
}

#[test]
fn rejects_mismatched_layouts_and_block_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("objects");
    let store = Local::create(&p, Layout::Chunked).unwrap();
    assert!(Local::open(&p, Layout::Single).is_err());
    store.create_block(1, &mut &b"first"[..]).unwrap();
    assert!(store.create_block(1, &mut &b"second"[..]).is_err());
    let mut actual = Vec::new();
    store
        .read_block(1)
        .unwrap()
        .read_to_end(&mut actual)
        .unwrap();
    assert_eq!(actual, b"first");
}

#[test]
fn silent_truncation_cannot_publish() {
    let dir = tempfile::tempdir().unwrap();
    let replica = |name| Local::create(&dir.path().join(name), Layout::Chunked).unwrap();
    let source = replica("source");
    let target = replica("target");
    let rev = source.publish(None, &mut &b"sealed head"[..]).unwrap();
    source.create_block(1, &mut &b"sealed block"[..]).unwrap();
    let short = io::ErrorKind::UnexpectedEof;
    assert_eq!(
        transfer(&Fault(&source, short), rev, &[], &target, None)
            .unwrap_err()
            .kind(),
        short
    );
    let corrupt = io::ErrorKind::InvalidData;
    assert_eq!(
        transfer(&source, rev, &[1], &Fault(&target, corrupt), None)
            .unwrap_err()
            .kind(),
        corrupt
    );
    assert_eq!(target.revision().unwrap(), None);
}

use sorocrypt_core::*;
use std::fs;
use tempfile::tempdir;

const PW: &str = "fixture only";
const NEW: &str = "second password";

#[test]
fn independent_fixture() {
    let dir = tempdir().unwrap();
    let vault = dir.path().join("test.soro");
    let bytes = hex::decode(include_str!("../../../tests/v1.hex").trim()).unwrap();
    fs::write(&vault, &bytes).unwrap();
    let out = dir.path().join("out");
    export(&vault, PW, &out).unwrap();
    assert_eq!(
        fs::read(out.join("test/ä.txt")).unwrap(),
        "päivää 🌲".as_bytes()
    );
    for i in [0, 24, 55, 128, bytes.len() - 1] {
        let mut bad = bytes.clone();
        bad[i] ^= 1;
        fs::write(&vault, bad).unwrap();
        assert!(verify(&vault, PW).is_err());
    }
}

#[test]
fn round_trip() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let p = |name| dir.path().join(name);
    let a = p("a.soro");
    let b = p("b.soro");
    let c = p("c.soro");
    let d = p("d.soro");
    fs::create_dir_all(p("tree/ä/empty"))?;
    fs::write(p("tree/zero"), [])?;
    let data = vec![37u8; 4194305];
    fs::write(p("tree/ä/file"), &data)?;
    create(&a, PW, false)?;
    assert!(create(&a, PW, false).is_err());
    assert!(list(&a, "wrong").is_err());
    import(&a, PW, &p("tree"))?;
    assert_eq!(list(&a, PW)?.len(), 5);
    assert!(import(&a, PW, &p("tree")).is_err());
    convert(&a, PW, &b, true)?;
    convert(&b, PW, &c, false)?;
    assert_eq!(fs::read(&a)?, fs::read(&c)?);
    convert(&c, PW, &d, true)?;
    convert(&d, PW, &p("copy"), true)?;
    convert(&c, PW, &p("copy.soro"), false)?;
    change_password(&c, PW, NEW)?;
    assert!(verify(&c, PW).is_err());
    assert_eq!(&fs::read(&a)?[124..], &fs::read(&c)?[124..]);
    export(&c, NEW, &p("out"))?;
    assert!(p("out/tree/ä/empty").is_dir());
    assert_eq!(fs::metadata(p("out/tree/zero"))?.len(), 0);
    assert_eq!(fs::read(p("out/tree/ä/file"))?, data);
    assert!(export(&c, NEW, &p("out")).is_err());
    let id = list(&d, PW)?
        .into_iter()
        .flat_map(|e| e.blocks)
        .next()
        .unwrap();
    fs::remove_file(d.join(id))?;
    assert!(verify(&d, PW).is_err());
    verify(&a, PW)
}

#[cfg(unix)]
#[test]
fn link_and_lock() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("test");
    create(&path, PW, true)?;
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(path.join("index"), &link)?;
    assert!(import(&path, PW, &link).is_err());
    let guard = fs::File::open(dir.path().join("test.lock"))?;
    guard.try_lock()?;
    assert!(change_password(&path, PW, NEW).is_err());
    verify(&path, PW)
}

#[test]
fn failed_operations_leave_original_intact() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("vault");
    let source = dir.path().join("source");
    fs::write(&source, b"synthetic bytes")?;
    create(&path, PW, true)?;
    import(&path, PW, &source)?;
    let before = fs::read(path.join("index"))?;
    assert!(import(&path, PW, &source).is_err());
    assert_eq!(before, fs::read(path.join("index"))?);
    let id = list(&path, PW)?[0].blocks[0].clone();
    let block = fs::read(path.join(&id))?;
    change_password(&path, PW, NEW)?;
    assert_eq!(block, fs::read(path.join(&id))?);
    fs::write(path.join(id), vec![0; block.len()])?;
    let target = dir.path().join("failed.soro");
    assert!(convert(&path, NEW, &target, false).is_err());
    assert!(!target.exists());
    Ok(())
}

#[test]
#[ignore = "large synthetic tree benchmark"]
fn large_tree() -> anyhow::Result<()> {
    let root = tempdir()?;
    let vault = root.path().join("benchmark.soro");
    let tree = root.path().join("tree");
    fs::create_dir(&tree)?;
    for i in 0..2000 {
        fs::write(tree.join(i.to_string()), i.to_string())?;
    }
    fs::File::create(tree.join("large"))?.set_len(512 * 1024 * 1024)?;
    let start = std::time::Instant::now();
    create(&vault, PW, true)?;
    let created = start.elapsed();
    import(&vault, PW, &tree)?;
    let imported = start.elapsed();
    verify(&vault, PW)?;
    eprintln!(
        "create {created:?}, import + verify {:?}, verify {:?}",
        imported - created,
        start.elapsed() - imported
    );
    assert_eq!(list(&vault, PW)?.len(), 2002);
    Ok(())
}

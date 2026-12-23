use serde_json::{json, Value};
use sorocrypt_core::{Engine, Request};
use std::fs;
use tempfile::tempdir;

fn call(engine: &Engine, r: Value) -> Value {
    engine.execute(serde_json::from_value::<Request>(r).unwrap(), None)
}
fn ok(engine: &Engine, r: Value) -> Value {
    let response = call(engine, r);
    assert!(response.get("error").is_none(), "{response}");
    response
}
#[test]
fn edits_and_selection() -> anyhow::Result<()> {
    for chunked in [false, true] {
        let dir = tempdir()?;
        let p = |s: &str| dir.path().join(s);
        let vault = p("sample.soro");
        let engine = Engine::default();
        let id = ok(
            &engine,
            json!({"op":"create","chunked":chunked,"path":vault,"password":"public fixture"}),
        )["session"]
            .clone();
        fs::create_dir_all(p("abc/x/y/z/u/v/ä"))?;
        fs::create_dir_all(p("a/empty"))?;
        fs::write(p("a/note.txt"), "autumn")?;
        fs::write(p("abc/note.txt"), "spring")?;
        fs::write(p("b"), vec![77; 4194311])?;
        ok(&engine, json!({"op":"mkdir","session":id,"name":"files"}));
        let info = ok(
            &engine,
            json!({"op":"import","session":id,"other":"files","paths":[p("a"),p("abc"),p("b")]}),
        );
        assert_eq!(info["count"], 3);
        assert!(call(
            &engine,
            json!({"op":"import","session":id,"other":"files","paths":[p("a")]})
        )
        .get("error")
        .is_some());
        assert!(call(
            &engine,
            json!({"op":"export","session":id,"other":p("bad"),"paths":["files/../a"]})
        )
        .get("error")
        .is_some());
        assert!(!p("bad").exists());
        ok(
            &engine,
            json!({"op":"export","session":id,"other":p("out"),"paths":["files/a","files/b"]}),
        );
        assert!(!p("out/files/abc").exists());
        assert!(p("out/files/a/empty").is_dir());
        assert_eq!(fs::read(p("out/files/b"))?, fs::read(p("b"))?);
        ok(
            &engine,
            json!({"op":"rename","session":id,"paths":["files/a"],"other":"files/renamed"}),
        );
        ok(
            &engine,
            json!({"op":"move","session":id,"paths":["files/renamed"],"other":"files/abc/inner"}),
        );
        ok(
            &engine,
            json!({"op":"export","session":id,"other":p("one"),"paths":["files/abc/inner/note.txt"]}),
        );
        assert_eq!(fs::read(p("one/files/abc/inner/note.txt"))?, b"autumn");
        assert!(!p("one/files/abc/note.txt").exists());
        assert_eq!(
            call(
                &engine,
                json!({"op":"delete","session":id,"paths":["files/abc"]})
            )["error"],
            "invalid"
        );
        assert_eq!(
            ok(
                &engine,
                json!({"op":"delete","session":id,"paths":["files/abc"],"confirm":true})
            )["count"],
            1
        );
        engine.lock();
        assert_eq!(
            call(&engine, json!({"op":"list","session":id}))["error"],
            "locked"
        );
        let ro = ok(
            &engine,
            json!({"op":"open","readonly":true,"path":vault,"password":"public fixture"}),
        );
        assert_eq!(
            call(
                &engine,
                json!({"op":"mkdir","session":ro["session"],"name":"x"})
            )["error"],
            "readonly"
        );
        ok(&engine, json!({"op":"verify","session":ro["session"]}));
    }
    Ok(())
}

// A deterministic cancellation point inside a SAF-style callback.
struct Interrupt<'a> {
    engine: &'a Engine,
    lock: bool,
}
impl sorocrypt_core::Documents for Interrupt<'_> {
    fn start(&self, _: &str) -> bool {
        true
    }
    fn read(&self, n: u32) -> Vec<u8> {
        if self.lock {
            self.engine.lock();
        } else {
            call(self.engine, json!({"op":"cancel"}));
        }
        vec![1; n as usize]
    }
    fn begin(&self, _: &str, _: bool) -> bool {
        false
    }
    fn write(&self, _: &[u8]) -> bool {
        false
    }
    fn end(&self) -> bool {
        true
    }
}

#[test]
fn lock_and_cancel_during_import() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let path = dir.path().join("v.soro");
    let engine = Engine::default();
    let id = ok(
        &engine,
        json!({"op":"create","path":path,"password":"public fixture"}),
    )["session"]
        .clone();
    let before = fs::read(&path)?;
    for lock in [false, true] {
        let request = serde_json::from_value(json!({"op":"import","session":id,"documents":[
            {"path":"private.txt","directory":false,"size":128,"uri":"synthetic"}
        ]}))?;
        let response = engine.execute(
            request,
            Some(&Interrupt {
                engine: &engine,
                lock,
            }),
        );
        assert_eq!(
            response,
            json!({"error":if lock{"locked"}else{"cancelled"}})
        );
        assert_eq!(fs::read(&path)?, before);
    }
    assert_eq!(
        call(&engine, json!({"op":"list","session":id})),
        json!({"error":"locked"})
    );
    Ok(())
}

#[test]
fn preview_and_stale_session() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let vault = dir.path().join("vault");
    let text = dir.path().join("x.txt");
    let png = dir.path().join("x.png");
    fs::write(&text, "<script>test</script>")?;
    image::RgbImage::new(280, 210).save(&png)?;
    let engine = Engine::default();
    let token = ok(
        &engine,
        json!({"op":"create","path":vault,"password":"public fixture","chunked":true}),
    )["session"]
        .clone();
    let second = Engine::default();
    let other = ok(
        &second,
        json!({"op":"open","path":vault,"password":"public fixture"}),
    )["session"]
        .clone();
    ok(
        &engine,
        json!({"op":"import","session":token,"paths":[text,png]}),
    );
    let stale = call(
        &second,
        json!({"op":"mkdir","session":other,"name":"stale"}),
    );
    assert_eq!(stale["error"], "changed");
    assert_eq!(
        ok(
            &engine,
            json!({"op":"preview","session":token,"other":"x.txt"})
        )["text"],
        "<script>test</script>"
    );
    let image = ok(
        &engine,
        json!({"op":"preview","session":token,"other":"x.png"}),
    );
    assert!(image["png"].as_str().unwrap().starts_with("iVBOR"));
    Ok(())
}

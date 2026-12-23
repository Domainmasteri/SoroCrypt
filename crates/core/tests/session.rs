use serde_json::{json, Value};
use sorocrypt_core::{Engine, Request};
use std::fs;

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
        let dir = tempfile::tempdir()?;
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
        ok(&engine, json!({"op":"mkdir","session":id,"name":"files"}))?;
        let info = ok(
            &engine,
            json!({"op":"import","session":id,"other":"files","paths":[p("a"),p("abc"),p("b")]}),
        )?;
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
        )?;
        assert!(!p("out/files/abc").exists());
        assert!(p("out/files/a/empty").is_dir());
        assert_eq!(fs::read(p("out/files/b"))?, fs::read(p("b"))?);
        ok(
            &engine,
            json!({"op":"rename","session":id,"paths":["files/a"],"other":"files/renamed"}),
        )?;
        ok(
            &engine,
            json!({"op":"move","session":id,"paths":["files/renamed"],"other":"files/abc/inner"}),
        )?;
        ok(
            &engine,
            json!({"op":"export","session":id,"other":p("one"),"paths":["files/abc/inner/note.txt"]}),
        )?;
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
        ok(&engine, json!({"op":"verify","session":ro["session"]}))?;
    }
    Ok(())
}

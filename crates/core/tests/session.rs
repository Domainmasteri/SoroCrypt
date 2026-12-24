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

#[test]
fn batch_transfer() -> anyhow::Result<()> {
    for chunked in [false, true] {
        let dir = tempdir()?;
        let p = |s: &str| dir.path().join(s);
        fs::create_dir_all(p("A/B"))?;
        fs::write(p("A/B/Ää.txt"), "exact 🌲")?;
        fs::write(p("other"), "second")?;
        let e = Engine::default();
        let id = ok(
            &e,
            json!({"op":"create","chunked":chunked,"path":p("v"),"password":"public fixture"}),
        )["session"]
            .clone();
        ok(
            &e,
            json!({"op":"import","session":id,"paths":[p("A"),p("other")]}),
        );
        for other in ["A", "A/B", "../", "missing", "other"] {
            assert_eq!(
                call(
                    &e,
                    json!({"op":"move-to","session":id,"paths":["A"],"other":other})
                )["error"],
                "invalid"
            );
        }
        let targets = json!(["A", "other", "A/B", "A/B/Ää.txt", "other"]);
        ok(
            &e,
            json!({"op":"duplicate","session":id,"name":"D","paths":targets}),
        );
        assert_eq!(
            call(
                &e,
                json!({"op":"move-to","session":id,"other":"D","paths":targets})
            )["error"],
            "exists"
        );
        ok(
            &e,
            json!({"op":"move-to","session":id,"other":"D","paths":targets,"conflict":"both"}),
        );
        ok(&e, json!({"op":"export","session":id,"other":p("output")}));
        assert!(!p("output/A").exists());
        for sub in ["A", "A (2)"] {
            assert_eq!(
                fs::read(p(&format!("output/D/{sub}/B/Ää.txt")))?,
                fs::read(p("A/B/Ää.txt"))?
            );
        }
        assert_eq!(fs::read(p("output/D/other (2)"))?, b"second");
    }
    Ok(())
}

#[test]
fn phone_photos() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let p = |s: &str| dir.path().join(s);
    let mut img = image::RgbImage::new(4000, 3000);
    let mut x = 1u32;
    for b in img.as_mut() {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        *b = (x >> 24) as u8;
    }
    img.save(p("big.jpg"))?;
    assert!(p("big.jpg").metadata()?.len() > 4194304);
    drop(img);
    image::RgbImage::new(4000, 3000).save(p("big.png"))?;
    image::RgbImage::new(8193, 10).save(p("limit.png"))?;
    image::RgbImage::new(640, 480).save(p("x.webp"))?;
    fs::write(p("bad.png"), "bad")?;
    for chunked in [false, true] {
        let e = Engine::default();
        let id=ok(&e,json!({"op":"create","chunked":chunked,"path":p(if chunked{"c"}else{"v"}),"password":"public fixture"}))["session"].clone();
        ok(
            &e,
            json!({"op":"import","session":id,"paths":[p("big.jpg"),p("big.png"),p("limit.png"),p("bad.png"),p("x.webp")]}),
        );
        for name in ["big.jpg", "big.png", "x.webp"] {
            for op in ["thumb", "preview"] {
                let result = ok(&e, json!({"op":op,"session":id,"other":name}));
                assert!(result["png"].as_str().unwrap().starts_with("iVBOR"));
            }
        }
        for name in ["limit.png", "bad.png"] {
            assert_eq!(
                call(&e, json!({"op":"preview","session":id,"other":name}))["error"],
                "previewError"
            );
        }
        e.lock();
        assert_eq!(
            call(&e, json!({"op":"preview","session":id,"other":"big.jpg"}))["error"],
            "locked"
        );
    }
    Ok(())
}

#[test]
fn remove_authenticated_files_only() -> anyhow::Result<()> {
    for chunked in [false, true] {
        let dir = tempdir()?;
        let path = dir.path().join("v.soro");
        let e = Engine::default();
        ok(
            &e,
            json!({"op":"create","path":path,"password":"public fixture","chunked":chunked}),
        );
        if chunked {
            fs::write(path.join("external"), "keep")?
        }
        for (ro, name, confirm) in [
            (true, "v.soro", true),
            (false, "wrong", true),
            (false, "v.soro", false),
            (false, "v.soro", true),
        ] {
            let id = ok(
                &e,
                json!({"op":"open","readonly":ro,"path":path,"password":"public fixture"}),
            )["session"]
                .clone();
            let reply = call(
                &e,
                json!({"op":"destroy","session":id,"name":name,"confirm":confirm}),
            );
            if ro || name != "v.soro" || !confirm {
                assert!(reply.get("error").is_some());
                assert!(path.exists());
            } else {
                assert_eq!(reply["deleted"], true);
            }
        }
        if chunked {
            assert_eq!(fs::read(path.join("external"))?, b"keep");
            assert!(!path.join("index").exists())
        } else {
            assert!(!path.exists())
        }
    }
    Ok(())
}

#[test]
fn portable_credentials() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let p = |s: &str| dir.path().join(s);
    let pw = "Päivää 🌲 Straße 漢字";
    let engine = Engine::default();
    let e = &engine;
    for key in ["key.sorokey", "other"] {
        ok(e, json!({"op":"keygen","path":p(key)}));
    }
    fs::create_dir(p("移動"))?;
    fs::rename(p("key.sorokey"), p("移動/key"))?;
    let file = p("移動/key");
    let source = p("public.soro");
    let bytes = hex::decode(include_str!("../../../tests/v1.hex").trim())?;
    fs::write(&source, &bytes)?;
    for method in ["password", "key", "and", "or"] {
        let id = ok(
            e,
            json!({"op":"open","path":source,"password":"fixture only"}),
        )["session"]
            .clone();
        let path = p(method);
        let password = if method == "key" { "" } else { pw };
        let keyfile = if method == "password" {
            ""
        } else {
            file.to_str().unwrap()
        };
        ok(
            e,
            json!({"op":"rekey","session":id,"other":path,"method":method,"next":password,"keyfile":keyfile}),
        );
        e.lock();
        assert_eq!(fs::read(&source)?, bytes);
        let mut current = path;
        for chunked in [false, true] {
            let login = |pwd: &str, key: &str| json!({"op":"open","path":current,"password":pwd,"keyfile":key});
            assert_eq!(
                call(e, login(password, p("other").to_str().unwrap()))["error"],
                "unlock"
            );
            if matches!(method, "key" | "and") {
                assert_eq!(call(e, login(password, ""))["error"], "unlock");
            }
            if method == "and" {
                assert_eq!(call(e, login("", keyfile))["error"], "unlock");
            }
            if method == "or" {
                ok(e, login("", keyfile));
            }
            let info = ok(
                e,
                login(password, if method == "or" { "" } else { keyfile }),
            );
            assert_eq!(info["format"], "SORO0002");
            assert_eq!(info["method"], method);
            let dst = p(&format!("out-{method}-{chunked}"));
            ok(
                e,
                json!({"op":"export","session":info["session"],"other":dst}),
            );
            assert_eq!(fs::read(dst.join("test/ä.txt"))?, "päivää 🌲".as_bytes());
            let next = p(&format!("{method}-{chunked}"));
            ok(
                e,
                json!({"op":"convert","session":info["session"],"other":next,"chunked":!chunked}),
            );
            current = next;
        }
    }
    Ok(())
}

#[test]
fn device_binding_requires_matching_header() -> anyhow::Result<()> {
    let dir = tempdir()?;
    let e = Engine::default();
    let pw = "public fixture";
    for method in ["", "password"] {
        let path = dir.path().join(format!("v{method}"));
        let id = ok(
            &e,
            json!({"op":"create","method":method,"path":path,"password":pw}),
        )["session"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(e.enroll(&id, "wrong").is_err());
        let material = e.enroll(&id, pw)?;
        e.lock();
        assert!(e.enroll(&id, pw).is_err());
        let open = || {
            e.execute(
                Request {
                    op: "open".into(),
                    path: path.to_str().unwrap().into(),
                    device: Some(material.clone()),
                    ..Request::default()
                },
                None,
            )
        };
        let device = open();
        ok(
            &e,
            json!({"op":"change-password","next":"replacement passphrase","session":device["session"]}),
        );
        assert_eq!(open()["error"], "unlock");
    }
    Ok(())
}

#[test]
fn verified_location_and_documents() -> anyhow::Result<()> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    for chunked in [false, true] {
        let dir = tempdir()?;
        let p = |s: &str| dir.path().join(s);
        let e = Engine::default();
        let pw = "public fixture";
        let id=ok(&e,json!({"op":"create","method":"password","password":pw,"chunked":chunked,"path":p("old.soro")}))["session"].clone();
        let pdf = b"%PDF-1.6\n% synthetic transport fixture\n%%EOF";
        fs::write(p("file.pdf"), pdf)?;
        fs::write(p("a.md"), "first")?;
        fs::write(p("b.txt"), [0xff])?;
        fs::write(p("c.txt"), vec![b'a'; 1048577])?;
        ok(
            &e,
            json!({"op":"import","session":id,"paths":[p("a.md"),p("file.pdf"),p("b.txt"),p("c.txt")]}),
        );
        for (file, error) in [
            ("b.txt", "textError"),
            ("c.txt", "limit"),
            ("file.pdf", "invalid"),
        ] {
            assert_eq!(
                call(&e, json!({"op":"read-text","session":id,"other":file}))["error"],
                error
            );
        }
        let doc = ok(&e, json!({"op":"read-text","session":id,"other":"a.md"}));
        assert_eq!(doc["text"], "first");
        let text = "\u{feff}Hyvää päivää 🌲\r\n";
        let edit = json!({"op":"save-text","session":id,"revision":doc["revision"],"other":"a.md","text":text});
        ok(&e, edit.clone());
        assert_eq!(call(&e, edit)["error"], "staleText");
        assert_eq!(
            ok(&e, json!({"op":"read-pdf","session":id,"other":"file.pdf"}))["pdf"],
            STANDARD.encode(pdf)
        );
        fs::write(p("existing"), "keep")?;
        for name in ["existing", "../new", "wrong/bad"] {
            assert!(call(
                &e,
                json!({"op":"rename-vault","session":id,"confirm":true,"name":name})
            )
            .get("error")
            .is_some());
        }
        assert_eq!(fs::read(p("existing"))?, b"keep");
        ok(
            &e,
            json!({"op":"rename-vault","session":id,"confirm":true,"name":"Aä.soro"}),
        );
        assert!(!p("old.soro").exists());
        assert!(call(
            &e,
            json!({"op":"relocate","session":id,"confirm":true,"other":p("missing/Aä.soro")})
        )
        .get("error")
        .is_some());
        fs::create_dir(p("dest"))?;
        let destination = p("dest/Aä.soro");
        let state = ok(
            &e,
            json!({"op":"relocate","session":id,"confirm":true,"other":destination}),
        );
        assert_eq!(state["location"], json!(destination));
        ok(&e, json!({"op":"mkdir","session":id,"name":"after"}));
        e.lock();
        assert_eq!(sorocrypt_core::list(&p("Aä.soro"), pw)?.len(), 4);
        assert_eq!(sorocrypt_core::list(&destination, pw)?.len(), 5);
        sorocrypt_core::export(&destination, pw, &p("output"))?;
        assert_eq!(fs::read(p("output/a.md"))?, text.as_bytes());
        assert_eq!(fs::read(p("output/file.pdf"))?, pdf);
        let ro = ok(
            &e,
            json!({"op":"open","readonly":true,"path":destination,"password":pw}),
        );
        for op in ["rename-vault", "save-text", "relocate"] {
            assert_eq!(
                call(&e, json!({"op":op,"session":ro["session"],"confirm":true}))["error"],
                "readonly"
            );
        }
    }
    Ok(())
}

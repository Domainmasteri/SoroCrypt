use sorocrypt_core::{Documents, Engine, Request};
use std::sync::{Arc, LazyLock};
use zeroize::Zeroizing;

uniffi::setup_scaffolding!();
static ENGINE: LazyLock<Arc<Engine>> = LazyLock::new(Engine::shared);

#[uniffi::export(callback_interface)]
pub trait Streams: Send + Sync {
    fn open_input(&self, uri: String) -> bool;
    fn read_block(&self, count: u32) -> Vec<u8>;
    fn create_entry(&self, path: String, directory: bool) -> bool;
    fn write_block(&self, data: Vec<u8>) -> bool;
    fn close_stream(&self) -> bool;
}
struct Adapter(Box<dyn Streams>);
impl Documents for Adapter {
    fn start(&self, uri: &str) -> bool {
        self.0.open_input(uri.into())
    }
    fn read(&self, n: u32) -> Vec<u8> {
        self.0.read_block(n)
    }
    fn begin(&self, path: &str, directory: bool) -> bool {
        self.0.create_entry(path.into(), directory)
    }
    fn write(&self, data: &[u8]) -> bool {
        self.0.write_block(data.into())
    }
    fn end(&self) -> bool {
        self.0.close_stream()
    }
}
#[uniffi::export]
pub fn dispatch(body: String, streams: Box<dyn Streams>) -> String {
    let body = Zeroizing::new(body);
    match serde_json::from_str::<Request>(&body) {
        Ok(request) => ENGINE.execute(request, Some(&Adapter(streams))).to_string(),
        Err(_) => String::from(r#"{"error":"invalid"}"#),
    }
}
#[uniffi::export]
pub fn lock_vault() {
    ENGINE.lock();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    struct Sink;
    impl Streams for Sink {
        fn open_input(&self, _: String) -> bool {
            false
        }
        fn read_block(&self, _: u32) -> Vec<u8> {
            vec![]
        }
        fn create_entry(&self, _: String, _: bool) -> bool {
            true
        }
        fn write_block(&self, bytes: Vec<u8>) -> bool {
            bytes == "päivää 🌲".as_bytes()
        }
        fn close_stream(&self) -> bool {
            true
        }
    }
    fn run(body: Value) -> Value {
        serde_json::from_str(&dispatch(body.to_string(), Box::new(Sink))).unwrap()
    }
    #[test]
    fn mobile_bridge_interop() {
        let dir = tempfile::tempdir().unwrap();
        let fixture = dir.path().join("fixture.soro");
        std::fs::write(
            &fixture,
            hex::decode(include_str!("../../../tests/v1.hex").trim()).unwrap(),
        )
        .unwrap();
        let response = run(json!({"op":"open","path":fixture,"password":"fixture only"}));
        let id = &response["session"];
        assert_eq!(run(json!({"op":"export","session":id}))["count"], 1);
        let copy = dir.path().join("copy");
        assert_eq!(
            run(json!({"op":"convert","session":id,"other":copy,"chunked":true}))["count"],
            1
        );
        lock_vault();
        sorocrypt_core::verify(&copy, "fixture only").unwrap();
    }
}

#[uniffi::export]
pub fn new_key_file() -> Vec<u8> {
    sorocrypt_core::generate_key()
        .map(|bytes| bytes.to_vec())
        .unwrap_or_default()
}

#[uniffi::export]
pub fn enroll_device(session: String, password: String) -> Vec<u8> {
    let password = Zeroizing::new(password);
    ENGINE
        .enroll(&session, &password)
        .map(|k| k.to_vec())
        .unwrap_or_default()
}

#[uniffi::export]
pub fn open_device(path: String, readonly: bool, material: Vec<u8>) -> String {
    let data = Zeroizing::new(material);
    let Ok(bytes) = <[u8; 32]>::try_from(&data[..]) else {
        return r#"{"error":"unlock"}"#.into();
    };
    ENGINE
        .execute(
            Request {
                op: "open".into(),
                path,
                readonly,
                device: Some(Zeroizing::new(bytes)),
                ..Request::default()
            },
            None,
        )
        .to_string()
}

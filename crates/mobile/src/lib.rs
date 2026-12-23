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

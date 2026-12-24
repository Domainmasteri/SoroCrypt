use super::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zeroize::Zeroize;

pub trait Documents: Send + Sync {
    fn start(&self, uri: &str) -> bool;
    fn read(&self, n: u32) -> Vec<u8>;
    fn begin(&self, path: &str, directory: bool) -> bool;
    fn write(&self, data: &[u8]) -> bool;
    fn end(&self) -> bool;
}
#[derive(Deserialize)]
pub struct Document {
    pub path: String,
    pub uri: String,
    pub size: u64,
    pub directory: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Request {
    pub op: String,
    pub session: String,
    pub password: String,
    pub next: String,
    pub path: String,
    pub paths: Vec<String>,
    pub other: String,
    pub name: String,
    pub conflict: String,
    pub text: String,
    pub revision: String,
    pub method: String,
    pub keyfile: String,
    #[serde(skip)]
    pub device: Option<crypto::Key>,
    pub chunked: bool,
    pub readonly: bool,
    pub confirm: bool,
    pub documents: Vec<Document>,
}

struct Active {
    id: String,
    vault: Vault,
    epoch: u64,
}
#[derive(Default)]
pub struct Engine {
    state: Mutex<Option<Active>>,
    last: Mutex<Option<Instant>>,
    epoch: AtomicU64,
    progress: Progress,
    decoding: Mutex<()>,
    previews: Progress,
}

fn code(error: &anyhow::Error) -> &'static str {
    match error.to_string().as_str() {
        "incomplete" => "incomplete",
        "textError" => "textError",
        "pdfError" => "pdfError",
        "staleText" => "staleText",
        "unlock" => "unlock",
        "changed" => "changed",
        "cancelled" => "cancelled",
        "busy" => "busyError",
        "locked" => "locked",
        "space" => "space",
        "limit" => "limit",
        "exists" => "exists",
        "readonly" => "readonly",
        "invalid" | "confirm" => "invalid",
        "authentication failed" => "corrupt",
        "previewError" => "previewError",
        _ => match error.downcast_ref::<std::io::Error>().map(|e| e.kind()) {
            Some(std::io::ErrorKind::AlreadyExists) => "exists",
            Some(std::io::ErrorKind::StorageFull) => "space",
            Some(_) => "io",
            _ => "error",
        },
    }
}

impl Engine {
    pub fn shared() -> Arc<Self> {
        let engine = Arc::new(Self::default());
        let weak = Arc::downgrade(&engine);
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(2));
            let Some(engine) = weak.upgrade() else { break };
            engine.expire();
        });
        engine
    }
    fn expire_stale(&self) {
        if let Ok(mut state) = self.state.try_lock() {
            if state
                .as_ref()
                .is_some_and(|s| s.epoch != self.epoch.load(Ordering::SeqCst))
            {
                *state = None;
            }
        }
    }
    fn expire(&self) {
        self.expire_stale();
        let mut last = self.last.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() >= Duration::from_secs(300)) {
            *last = None;
            self.invalidate();
        }
    }
    fn invalidate(&self) {
        self.previews.cancel.fetch_add(1, Ordering::SeqCst);
        self.epoch.fetch_add(1, Ordering::SeqCst);
        self.progress.cancel.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut state) = self.state.try_lock() {
            *state = None;
        }
    }
    pub fn lock(&self) {
        *self.last.lock().unwrap() = None;
        self.invalidate();
    }
    pub fn enroll(&self, session: &str, password: &str) -> Result<crypto::Key> {
        self.expire();
        let epoch = self.epoch.load(Ordering::SeqCst);
        let header = {
            let state = self.state.try_lock().map_err(|_| anyhow::anyhow!("busy"))?;
            let active = state.as_ref().context("locked")?;
            ensure!(
                active.id == session && active.epoch == epoch && !active.vault.readonly,
                "locked"
            );
            active.vault.reader()?;
            active.vault.header.clone()
        };
        let material = crypto::device_material(&header, password)?;
        ensure!(epoch == self.epoch.load(Ordering::SeqCst), "locked");
        Ok(material)
    }
    pub fn execute(&self, mut request: Request, docs: Option<&dyn Documents>) -> Value {
        let result = self.run(&request, docs);
        request.password.zeroize();
        request.next.zeroize();
        request.text.zeroize();
        result.unwrap_or_else(|err| json!({"error":code(&err)}))
    }
    fn run(&self, r: &Request, docs: Option<&dyn Documents>) -> Result<Value> {
        self.expire();
        match r.op.as_str() {
            "keygen" if docs.is_none() => {
                write_key(&r.path)?;
                return Ok(json!({}));
            }
            "lock" => {
                self.lock();
                return Ok(json!({}));
            }
            "cancel" => {
                self.progress.cancel.fetch_add(1, Ordering::SeqCst);
                return Ok(json!({}));
            }
            "progress" => {
                return Ok(
                    json!({"done":self.progress.done.load(Ordering::Relaxed),"total":self.progress.total.load(Ordering::Relaxed)}),
                )
            }
            _ => {}
        }
        let epoch = self.epoch.load(Ordering::SeqCst);
        if matches!(r.op.as_str(), "preview" | "thumb") {
            let _slot = self
                .decoding
                .try_lock()
                .map_err(|_| anyhow::anyhow!("busy"))?;
            let job = self.previews.begin();
            let data = {
                let state = self.state.try_lock().map_err(|_| anyhow::anyhow!("busy"))?;
                let active = state.as_ref().context("locked")?;
                ensure!(active.id == r.session && active.epoch == epoch, "locked");
                let bytes = active.vault.preview_bytes(&r.other, &job);
                if self.epoch.load(Ordering::SeqCst) != epoch {
                    drop(state);
                    self.expire_stale();
                    anyhow::bail!("locked");
                }
                bytes?
            };
            let output = preview::render(&data, &r.other, r.op == "thumb", &job)?;
            ensure!(self.epoch.load(Ordering::SeqCst) == epoch, "locked");
            job.check()?;
            return Ok(output);
        }
        if r.op != "touch" {
            self.previews.cancel.fetch_add(1, Ordering::SeqCst);
        }
        if r.op == "cancel-preview" {
            return Ok(json!({}));
        }
        let mut state = self.state.try_lock().map_err(|_| anyhow::anyhow!("busy"))?;
        let job = self.progress.begin();
        let result = (|| -> Result<Value> {
            if matches!(r.op.as_str(), "open" | "create") {
                *state = None;
                let path = Path::new(&r.path);
                let key = read_key(&r.keyfile, docs)?;
                let mut vault = if let Some(device) = &r.device {
                    ensure!(
                        r.op == "open" && key.is_none() && r.password.is_empty(),
                        "unlock"
                    );
                    Vault::unlock_with(path, |h| Keys::device(h, device))?
                } else if r.op == "create" {
                    create_using(path, &r.password, r.chunked, &job, &r.method, key.as_ref())?
                } else {
                    Vault::with_key(path, &r.password, key.as_ref())?
                };
                job.check()?;
                vault.readonly = r.readonly;
                *state = Some(Active {
                    id: new_id()?,
                    vault,
                    epoch,
                });
            }
            let active = state.as_mut().context("locked")?;
            ensure!(
                active.epoch == epoch
                    && (matches!(r.op.as_str(), "open" | "create") || active.id == r.session),
                "locked"
            );
            job.check()?;
            let v = &mut active.vault;
            if r.op != "preview" {
                *self.last.lock().unwrap() = Some(Instant::now());
            }
            match r.op.as_str() {
                "touch" => return Ok(json!({})),
                "list" | "open" | "create" => {}
                "destroy" => {
                    let result = v.destroy(r, &job);
                    *state = None;
                    result?;
                    return Ok(json!({"deleted":true}));
                }
                "rename-vault" | "relocate" => v.relocate(r, &job)?,
                "read-text" | "read-pdf" => return v.document(r, &job),
                "verify" => v.verify(&job)?,
                "export" => v.export(Path::new(&r.other), &r.paths, docs, &job)?,

                _ => v.edit(r, docs, &job)?,
            }
            let items: Vec<_> = v
                .entries
                .iter()
                .map(|e| json!({"path":e.path,"size":e.size,"directory":e.directory}))
                .collect();
            Ok(
                json!({"location":v.path,"vaultId":format!("{:032x}",u128::from_be_bytes(v.keys.id)),"format":if v.header.len()==HEADER{"SORO0001"}else{"SORO0002"},"method":crypto::method(&v.header),"session":active.id,"items":items,"size":v.size(),"count":v.entries.iter().filter(|e|!e.directory).count(),"chunked":v.chunked,"readonly":v.readonly}),
            )
        })();
        if self.epoch.load(Ordering::SeqCst) != epoch {
            *state = None;
            anyhow::bail!("locked");
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_lock_cancels_previews_and_clears_state() {
        let engine = Engine::default();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.soro");
        std::fs::write(
            &path,
            hex::decode(include_str!("../../../tests/v1.hex").trim()).unwrap(),
        )
        .unwrap();
        let info = engine.execute(
            Request {
                op: "open".into(),
                path: path.to_str().unwrap().into(),
                password: "fixture only".into(),
                ..Request::default()
            },
            None,
        );
        assert!(info.get("session").is_some());
        let job = engine.previews.begin();
        *engine.last.lock().unwrap() = Some(Instant::now() - Duration::from_secs(301));
        engine.expire();
        assert!(engine.state.lock().unwrap().is_none());
        assert!(job.check().is_err());
    }
}

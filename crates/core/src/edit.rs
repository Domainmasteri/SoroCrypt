use super::*;
use std::collections::{HashMap, HashSet};
use std::io::{Seek, SeekFrom};

fn under(path: &str, root: &str) -> bool {
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|suffix| suffix.starts_with('/'))
}
fn child(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.into()
    } else {
        format!("{dir}/{name}")
    }
}
fn selection(entries: &[Entry], paths: &[String]) -> Result<HashSet<String>> {
    let names: HashSet<_> = entries.iter().map(|e| e.path.as_str()).collect();
    ensure!(paths.iter().all(|p| names.contains(p.as_str())), "invalid");
    Ok(paths.iter().cloned().collect())
}
fn selected(path: &str, set: &HashSet<String>) -> bool {
    let mut current = path;
    loop {
        if set.contains(current) {
            return true;
        }
        if let Some((parent, _)) = current.rsplit_once('/') {
            current = parent;
        } else {
            return false;
        }
    }
}
enum Source {
    Local(PathBuf),
    Provider(String),
    Text,
    Internal(usize, u64),
}
struct Plan {
    inputs: Vec<Source>,
    entries: Vec<Entry>,
    budget: usize,
}
impl Plan {
    fn push(&mut self, path: String, directory: bool, size: u64, input: Source) -> Result<()> {
        ensure!(
            path.len() <= 4096 && path.split('/').count() <= 128 && self.entries.len() < 150_000,
            "limit"
        );
        let count = size.div_ceil(BLOCK as u64);
        ensure!(count <= MAX_INDEX as u64 / 35, "limit");
        let cost = path.len() * 2 + 96 + count as usize * 35;
        self.budget = self.budget.checked_sub(cost).context("limit")?;
        let blocks = (0..count).map(|_| new_id()).collect::<Result<Vec<_>>>()?;
        self.entries.push(Entry {
            path,
            directory,
            size,
            blocks,
        });
        self.inputs.push(input);
        Ok(())
    }
    fn scan(&mut self, source: &Path, dir: &str, job: &Job) -> Result<()> {
        job.check()?;
        let name = source
            .file_name()
            .and_then(|n| n.to_str())
            .context("invalid")?;
        component(name)?;
        let path = child(dir, name);
        let meta = fs::symlink_metadata(source)?;
        ensure!(meta.is_file() || meta.is_dir(), "invalid");
        self.push(
            path.clone(),
            meta.is_dir(),
            if meta.is_dir() { 0 } else { meta.len() },
            Source::Local(source.into()),
        )?;
        if meta.is_dir() {
            for c in fs::read_dir(source)? {
                self.scan(&c?.path(), &path, job)?;
            }
        }
        Ok(())
    }
}

impl Vault {
    pub(super) fn export(
        &self,
        dest: &Path,
        paths: &[String],
        provider: Option<&dyn Documents>,
        job: &Job,
    ) -> Result<()> {
        let set = selection(&self.entries, paths)?;
        let mut parents = HashSet::new();
        for path in paths {
            let mut s = path.as_str();
            while let Some((p, _)) = s.rsplit_once('/') {
                parents.insert(p);
                s = p;
            }
        }
        let wanted = |e: &Entry| {
            set.is_empty() || parents.contains(e.path.as_str()) || selected(&e.path, &set)
        };
        let total = self
            .entries
            .iter()
            .filter(|e| wanted(e))
            .map(|e| e.size)
            .sum::<u64>();
        job.plan(self.size());
        let mut reader = self.reader()?;
        let marker = dest.join(format!(".incomplete-{}", new_id()?));
        if provider.is_none() {
            ensure!(!dest.try_exists()?, "exists");
            ensure!(
                !parent(dest)
                    .canonicalize()?
                    .starts_with(self.path.canonicalize()?),
                "invalid"
            );
            space(dest, total)?;
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder.create(dest)?;
            File::create_new(&marker)?.sync_all()?;
        }
        for e in &self.entries {
            job.check()?;
            let include = wanted(e);
            let mut out = None;
            if include {
                if let Some(d) = provider {
                    ensure!(d.begin(&e.path, e.directory), "io");
                } else if e.directory {
                    fs::create_dir(dest.join(&e.path))?;
                } else {
                    out = Some(File::create_new(dest.join(&e.path))?);
                }
            }
            for (i, id) in e.blocks.iter().enumerate() {
                job.check()?;
                let data = reader.block(id, e.len_at(i) + 40)?;
                let clear = open(&self.keys.content, &e.aad(&self.keys, i), &data)?;
                job.check()?;
                if let Some(file) = &mut out {
                    file.write_all(&clear)?;
                }
                if let Some(d) = provider.filter(|_| include) {
                    ensure!(d.write(&clear), "io");
                }
                job.add(clear.len());
            }
            if let Some(file) = out {
                file.sync_all()?;
            }
            if let Some(d) = provider.filter(|_| include && !e.directory) {
                ensure!(d.end(), "io");
            }
        }
        reader.finish()?;
        job.check()?;
        if provider.is_none() {
            fs::remove_file(marker)?;
        }
        Ok(())
    }

    pub(super) fn edit(
        &mut self,
        r: &Request,
        provider: Option<&dyn Documents>,
        job: &Job,
    ) -> Result<()> {
        let rotate = r.op == "rekey";
        let copy = r.op == "convert" || rotate;
        ensure!(copy || !self.readonly, "readonly");
        let target = if copy {
            PathBuf::from(&r.other)
        } else {
            self.path.clone()
        };
        let chunked = if copy { r.chunked } else { self.chunked };
        if copy {
            ensure!(!target.try_exists()?, "exists");
            ensure!(
                !parent(&target)
                    .canonicalize()?
                    .starts_with(self.path.canonicalize()?),
                "invalid"
            );
        }
        let _guard = lock(&target)?;
        let mut reader = self.reader()?;
        let mut header = self.header.clone();
        let mut plan = Plan {
            entries: vec![],
            inputs: vec![],
            budget: MAX_INDEX - self.manifest.len(),
        };
        let mut originals: Vec<Option<Entry>> = self.entries.iter().cloned().map(Some).collect();
        let fresh = if rotate {
            let k = Keys::fresh()?;
            let key = read_key(&r.keyfile, provider)?;
            header = k.wrap_v2(&r.method, &r.next, key.as_ref())?;
            Some(k)
        } else {
            None
        };
        let destination_keys = fresh.as_ref().unwrap_or(&self.keys);
        match r.op.as_str() {
            "import" | "mkdir" => {
                ensure!(
                    r.other.is_empty()
                        || self
                            .entries
                            .iter()
                            .any(|e| e.directory && e.path == r.other),
                    "invalid"
                );
                if r.op == "mkdir" {
                    component(&r.name)?;
                    plan.push(
                        child(&r.other, &r.name),
                        true,
                        0,
                        Source::Local(PathBuf::new()),
                    )?;
                } else if provider.is_some() {
                    ensure!(!r.documents.is_empty(), "invalid");
                    for doc in &r.documents {
                        job.check()?;
                        plan.push(
                            child(&r.other, &doc.path),
                            doc.directory,
                            doc.size,
                            Source::Provider(doc.uri.clone()),
                        )?;
                    }
                } else {
                    ensure!(!r.paths.is_empty(), "invalid");
                    let dst = self.path.canonicalize()?;
                    for path in &r.paths {
                        let src = Path::new(path).canonicalize()?;
                        ensure!(!dst.starts_with(&src) && !src.starts_with(&dst), "invalid");
                        plan.scan(Path::new(path), &r.other, job)?;
                    }
                }
            }
            "save-text" => {
                ensure!(r.revision == self.revision(), "staleText");
                ensure!(
                    manage::text_path(&r.other) && !r.text.contains('\0'),
                    "textError"
                );
                ensure!(r.text.len() <= manage::TEXT_LIMIT, "limit");
                let idx = self
                    .entries
                    .iter()
                    .position(|e| {
                        e.path == r.other && !e.directory && e.size <= manage::TEXT_LIMIT as u64
                    })
                    .context("invalid")?;
                originals[idx] = None;
                plan.push(r.other.clone(), false, r.text.len() as u64, Source::Text)?;
            }
            "delete" => {
                ensure!(r.confirm && !r.paths.is_empty(), "confirm");
                let set = selection(&self.entries, &r.paths)?;
                for e in &mut originals {
                    if selected(&e.as_ref().unwrap().path, &set) {
                        *e = None;
                    }
                }
            }
            "move-to" | "duplicate" => {
                ensure!(!r.paths.is_empty(), "invalid");
                let set = selection(&self.entries, &r.paths)?;
                let mut dest = r.other.clone();
                ensure!(
                    dest.is_empty() || self.entries.iter().any(|e| e.path == dest && e.directory),
                    "invalid"
                );
                let mut taken: HashSet<_> =
                    self.entries.iter().map(|e| e.path.to_lowercase()).collect();
                if !r.name.is_empty() {
                    component(&r.name).context("invalid")?;
                    dest = child(&dest, &r.name);
                    ensure!(taken.insert(dest.to_lowercase()), "exists");
                    plan.push(dest.clone(), true, 0, Source::Local(PathBuf::new()))?;
                }
                let mut targets = HashMap::new();
                let mut sequence = HashMap::new();
                for e in &self.entries {
                    let path = e.path.as_str();
                    if !set.contains(path)
                        || path
                            .rsplit_once('/')
                            .is_some_and(|(p, _)| selected(p, &set))
                    {
                        continue;
                    }
                    ensure!(!under(&dest, path), "invalid");
                    let target = child(&dest, path.rsplit('/').next().unwrap());
                    let mut candidate = target.clone();
                    if !taken.insert(candidate.to_lowercase()) {
                        match r.conflict.as_str() {
                            "skip" => continue,
                            "both" => {
                                let number = sequence.entry(target.to_lowercase()).or_insert(1);
                                let (stem, ext) = if !e.directory
                                    && target.rsplit('/').next().unwrap().contains('.')
                                {
                                    let pos = target.rfind('.').unwrap();
                                    target.split_at(pos)
                                } else {
                                    (target.as_str(), "")
                                };
                                loop {
                                    *number += 1;
                                    candidate = format!("{stem} ({number}){ext}");
                                    if taken.insert(candidate.to_lowercase()) {
                                        break;
                                    }
                                }
                            }
                            _ => anyhow::bail!("exists"),
                        }
                    }
                    targets.insert(path, candidate);
                }
                let mut offset = 0;
                let mut budget = MAX_INDEX;
                for (idx, e) in self.entries.iter().enumerate() {
                    job.check()?;
                    let mut root = e.path.as_str();
                    loop {
                        if let Some(to) = targets.get(root) {
                            let path = format!("{}{}", to, &e.path[root.len()..]);
                            budget = budget
                                .checked_sub(path.len() + 48 + 35 * e.blocks.len())
                                .context("limit")?;
                            if r.op == "duplicate" {
                                plan.push(
                                    path,
                                    e.directory,
                                    e.size,
                                    Source::Internal(idx, offset),
                                )?;
                            } else {
                                let item = originals[idx].as_mut().unwrap();
                                item.path = path;
                                for id in &mut item.blocks {
                                    *id = new_id()?;
                                }
                            }
                            break;
                        }
                        if let Some((parent, _)) = root.rsplit_once('/') {
                            root = parent;
                        } else {
                            break;
                        }
                    }
                    offset += e.size + 40 * e.blocks.len() as u64;
                }
            }
            "move" | "rename" => {
                ensure!(r.paths.len() == 1, "invalid");
                selection(&self.entries, &r.paths)?;
                let from = &r.paths[0];
                ensure!(!under(&r.other, from), "invalid");
                let mut cost = 0usize;
                for e in originals.iter_mut().flatten() {
                    if under(&e.path, from) {
                        let replacement = format!("{}{}", r.other, &e.path[from.len()..]);
                        ensure!(replacement.len() <= 4096, "limit");
                        e.path = replacement;
                        for id in &mut e.blocks {
                            *id = new_id()?;
                        }
                    }
                    cost += e.path.len() + e.blocks.len() * 35 + 48;
                    ensure!(cost <= MAX_INDEX, "limit");
                }
            }
            "change-password" => {
                ensure!(crypto::method(&self.header) == "password", "invalid");
                header = if self.header.len() == HEADER {
                    self.keys.wrap(&r.next)?
                } else {
                    self.keys.wrap_v2("password", &r.next, None)?
                };
                let changed = Keys::access(&header, &r.next, None)?;
                decode(&changed, &self.manifest)?;
            }
            "convert" | "rekey" => {}
            _ => anyhow::bail!("invalid"),
        }
        let mut entries: Vec<_> = originals.iter().flatten().cloned().collect();
        let existing = entries.len() + usize::from(r.op == "move-to" && !r.name.is_empty());
        entries.append(&mut plan.entries);
        // Only directories change order. Single-file records retain their file order.
        if r.op == "move-to" && !r.name.is_empty() {
            // The new directory carries no data records.
            plan.inputs.clear();
        }
        if matches!(r.op.as_str(), "move" | "rename" | "move-to") {
            entries.sort_by_key(|e| {
                if e.directory {
                    e.path.matches('/').count()
                } else {
                    usize::MAX
                }
            });
        }
        validate(&entries).context("invalid")?;
        let manifest = if rotate {
            encode(destination_keys, &entries)?
        } else if copy || r.op == "change-password" {
            self.manifest.clone()
        } else {
            encode(&self.keys, &entries)?
        };
        let size = entries.iter().map(|e| e.size).sum::<u64>();
        let stored = |e: &Entry| e.size + 40 * e.blocks.len() as u64;
        let space_needed = if !chunked {
            2 * entries.iter().map(stored).sum::<u64>()
        } else if copy {
            entries.iter().map(stored).sum()
        } else {
            entries[existing..].iter().map(stored).sum::<u64>()
                + self
                    .entries
                    .iter()
                    .zip(&originals)
                    .filter(|(old, new)| new.as_ref().is_some_and(|n| n.path != old.path))
                    .map(|(e, _)| stored(e))
                    .sum::<u64>()
        };
        space(
            &target,
            space_needed + manifest.len() as u64 + header.len() as u64 + 4,
        )?;
        job.plan(self.size() + entries[existing..].iter().map(|e| e.size).sum::<u64>() + size);
        job.check()?;
        let mut writer = Writer::new(&target, chunked, !copy)?;
        for (old, new) in self.entries.iter().zip(&originals) {
            job.check()?;
            for (i, id) in old.blocks.iter().enumerate() {
                job.check()?;
                let data = reader.block(id, old.len_at(i) + 40)?;
                let clear = open(&self.keys.content, &old.aad(&self.keys, i), &data)?;
                if let Some(e) = new {
                    if e.path == old.path && !rotate {
                        writer.block(id, &data, !copy)?;
                    } else {
                        let bytes = seal(
                            &destination_keys.content,
                            &e.aad(destination_keys, i),
                            &clear,
                        )?;
                        writer.block(&e.blocks[i], &bytes, false)?;
                    }
                }
                job.add(clear.len());
            }
        }
        reader.finish()?;
        let mut internal = if r.op == "duplicate" {
            Some(self.reader()?)
        } else {
            None
        };
        let start = if let Some(source) = &mut internal {
            source.stream.stream_position()?
        } else {
            0
        };
        for (e, input) in entries[existing..].iter().zip(plan.inputs) {
            job.check()?;
            if e.directory {
                continue;
            }
            let mut file = match input {
                Source::Local(path) => Some(regular(&path)?),
                Source::Text => {
                    if let Some(id) = e.blocks.first() {
                        let bytes =
                            seal(&self.keys.content, &e.aad(&self.keys, 0), r.text.as_bytes())?;
                        writer.block(id, &bytes, false)?;
                        job.add(r.text.len());
                    }
                    continue;
                }
                Source::Internal(idx, offset) => {
                    let src = internal.as_mut().context("invalid")?;
                    if !self.chunked {
                        src.stream.seek(SeekFrom::Start(start + offset))?;
                    }
                    let old = &self.entries[idx];
                    for (i, id) in old.blocks.iter().enumerate() {
                        job.check()?;
                        let bytes = src.block(id, old.len_at(i) + 40)?;
                        let data = open(&self.keys.content, &old.aad(&self.keys, i), &bytes)?;
                        writer.block(
                            &e.blocks[i],
                            &seal(&self.keys.content, &e.aad(&self.keys, i), &data)?,
                            false,
                        )?;
                        job.add(data.len());
                    }
                    continue;
                }
                Source::Provider(uri) => {
                    ensure!(provider.context("io")?.start(&uri), "io");
                    None
                }
            };
            for (i, id) in e.blocks.iter().enumerate() {
                job.check()?;
                let n = e.len_at(i);
                let buf = if let Some(file) = &mut file {
                    let mut b = Zeroizing::new(vec![0; n]);
                    file.read_exact(&mut b)?;
                    b
                } else {
                    Zeroizing::new(provider.context("io")?.read(n as u32))
                };
                ensure!(buf.len() == n, "io");
                writer.block(
                    id,
                    &seal(&self.keys.content, &e.aad(&self.keys, i), &buf)?,
                    false,
                )?;
                job.add(n);
            }
            job.check()?;
            if let Some(mut file) = file {
                ensure!(file.read(&mut [0])? == 0, "changed");
            } else {
                ensure!(provider.context("io")?.end(), "io");
            }
        }
        writer.commit(&header, &manifest, destination_keys, job)?;
        if !copy {
            self.entries = entries;
            self.header = header;
            self.manifest = manifest;
        }
        Ok(())
    }
}

impl Vault {
    pub(super) fn destroy(&self, r: &Request, job: &Job) -> Result<()> {
        ensure!(!self.readonly, "readonly");
        ensure!(
            r.confirm && self.path.file_name().and_then(|v| v.to_str()) == Some(&r.name),
            "confirm"
        );
        let _guard = lock(&self.path)?;
        self.verify(job)?;
        job.check()?;
        // Never recurse into a user directory. Once the index is removed only
        // ciphertext cleanup remains. Unreferenced files belong to no live entry.
        fs::remove_file(storage::index(&self.path, self.chunked))?;
        if self.chunked {
            for id in self.entries.iter().flat_map(|e| &e.blocks) {
                fs::remove_file(self.path.join(id)).context("incomplete")?;
            }
            if fs::read_dir(&self.path)?.next().is_none() {
                fs::remove_dir(&self.path)?;
            }
        }
        Ok(())
    }
}

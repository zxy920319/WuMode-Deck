//! Read the Deck registration through the pinned CLI. No shell command, body
//! or device selector comes from the WebView. Commit only complete snapshots.
use super::*;
use crate::{
    model_settings::assistant::projects,
    waza::{Effect, Library, Prompt},
};
use serde_json::json;
use std::time::Instant;

/// Start only a pinned Client, under the same local-only environment as
/// snapshot reads. Neither a WebView nor a checkout can nominate an executable.
pub fn adapter(root: &Path, pipe: &str) -> Result<std::process::Child> {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    if !valid(pipe) || !root.is_absolute() {
        return Err("invalid");
    }
    let home = profile().map_err(|_| "client")?;
    let client = Client::pinned(&home, crate::names::cli_image(&home), root)?;
    let mut env = client.env.clone();
    env.insert(
        "ProgramFiles".into(),
        std::env::var("ProgramFiles").map_err(|_| "client")?,
    );
    Command::new(&client.image)
        .env_clear()
        .envs(env)
        .args(["prompt-submit", "host", pipe])
        .current_dir(root)
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "client")
}

#[derive(Clone, Deserialize)]
struct Item {
    id: String,
    title: Option<String>,
    body: Option<String>,
    version: u64,
    revision: String,
    effect: Option<Effect>,
}
#[derive(Deserialize)]
struct Page {
    schema: u32,
    workspace_id: String,
    snapshot: String,
    items: Vec<Item>,
    next: Option<String>,
}
#[derive(Clone, Default)]
pub struct Snapshot {
    project: Option<Project>,
    rows: BTreeMap<String, Item>,
}
#[derive(Serialize)]
pub struct Match {
    id: String,
    version: u64,
    title: String,
    snippet: String,
    effect: bool,
}

fn digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
#[derive(Deserialize)]
struct Part {
    size: usize,
    sha256: String,
    data: String,
}

fn assemble(expected: &str, mut next: impl FnMut(usize) -> Result<Part>) -> Result<Vec<u8>> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use sha2::{Digest, Sha256};
    let mut buffer = Vec::new();
    const CHUNK: usize = 256 * 1024;
    for index in 0..132 {
        let part = next(index)?;
        if part.size == 0
            || part.size > 33 << 20
            || part.sha256 != expected
            || part.data.len() > 360000
            || part.size <= buffer.len()
        {
            return Err("invalid");
        }
        // PostgreSQL encode(bytea, 'base64') wraps output at 76 columns.
        let bytes = STANDARD
            .decode(part.data.replace(['\r', '\n'], ""))
            .map_err(|_| "invalid")?;
        if bytes.len() != (part.size - buffer.len()).min(CHUNK) {
            return Err("invalid");
        }
        buffer.extend_from_slice(&bytes);
        if part.size == buffer.len() {
            return if format!("{:x}", Sha256::digest(&buffer)) == expected {
                Ok(buffer)
            } else {
                Err("digest")
            };
        }
    }
    Err("limit")
}

/// Returns only the pinned Client path for the user's one-time hook review.
pub fn hook_image() -> Result<PathBuf> {
    let home = profile().map_err(|_| "client")?;
    let tmp = tempfile::tempdir().map_err(|_| "directory")?;
    let client = Client::pinned(&home, crate::names::cli_image(&home), tmp.path())?;
    let v = client.invoke(&["prompt-submit", "capabilities"])?;
    if !v["sources"].as_array().is_some_and(|a| {
        a.iter().any(|r| {
            r["source"] == "codex-desktop"
                && r["opt_in"] == true
                && r["binding"] == "native_turn_v1"
        })
    }) {
        return Err("unsupported");
    }
    Ok(client.image)
}

impl Snapshot {
    pub fn device(&self) -> Option<&str> {
        self.project.as_ref().map(|p|p.device_id.as_str())
    }
    pub fn origin(&self) -> Option<&str> {
        self.project
            .as_ref()
            .map(|p| p.origin.as_str())
            .filter(|v| trusted_origin(v))
    }
    pub fn effect(&self, id: &str) -> Option<&Effect> {
        self.rows.get(id)?.effect.as_ref()
    }
    pub fn download(&self, dir: &Path, id: &str) -> Result<Vec<u8>> {
        let effect = self.effect(id).ok_or("missing")?;
        let p = self.project.as_ref().ok_or("restricted")?;
        let thread = thread()?;
        let tmp = tempfile::tempdir().map_err(|_| "directory")?;
        let client = Client::local(&thread, tmp.path())?;
        let status = client.invoke(&p.args("status"))?;
        let caps = client.invoke(&p.args("capabilities"))?;
        p.check(&thread, &status, &caps)?;
        let mut total = None;
        assemble(&effect.sha256, |part| {
            if !self.current(dir) {
                return Err("changed");
            }
            let input =
                serde_json::to_vec(&json!({"kind":"waza","task":{"kind":"effect_get","effect":{
                    "id":effect.id,"version":effect.version,"part":part
                }}}))
                .map_err(|_| "invalid")?;
            let mut r = parse_reply(client.run(&p.args("manage"), &input, 20)?)?;
            if r["device_id"] != p.device_id
                || r["session_id"] != status["session_id"]
                || !self.current(dir)
            {
                return Err("changed");
            }
            let chunk: Part = serde_json::from_value(r["context"].take()).map_err(|_| "invalid")?;
            if *total.get_or_insert(chunk.size) != chunk.size {
                return Err("changed");
            }
            Ok(chunk)
        })
    }

    pub fn workspace(&self) -> &str {
        self.project.as_ref().map_or("", |p| &p.workspace_id)
    }
    pub fn current(&self, dir: &Path) -> bool {
        self.project
            .as_ref()
            .is_some_and(|p| projects::still_current(dir, p))
    }
    pub fn search(&self, query: &str) -> Vec<Match> {
        let q = query.trim().to_lowercase();
        self.rows
            .values()
            .filter_map(|item| {
                let title = item.title.as_ref()?;
                let text = item.body.as_ref()?;
                if !q.is_empty()
                    && !title.to_lowercase().contains(&q)
                    && !text.to_lowercase().contains(&q)
                {
                    return None;
                }
                Some(Match {
                    id: item.id.clone(),
                    version: item.version,
                    title: title.clone(),
                    snippet: text
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .chars()
                        .take(80)
                        .collect(),
                    effect: item.effect.is_some(),
                })
            })
            .collect()
    }
    pub fn authorized(&self, dir: &Path) -> Result<Self> {
        let thread = thread()?;
        let tmp = tempfile::tempdir().map_err(|_| "directory")?;
        let client = Client::local(&thread, tmp.path())?;
        let project = match self.project.as_ref().filter(|_| self.current(dir)) {
            Some(previous) => previous.clone(),
            None => projects::workspace_rows(dir, client.projects()?)?
                .into_iter()
                .find(|p| p.business_access && !p.access_pending)
                .ok_or("restricted")?,
        };
        let status = client.invoke(&project.args("status"))?;
        let caps = client.invoke(&project.args("capabilities"))?;
        project.check(&thread, &status, &caps)?;
        if caps["context"]["operations"]["waza.sync"]["status"] != "available" {
            return Err("unsupported");
        }
        let fresh = self.fetch(&project, |sync| {
            let input =
                serde_json::to_vec(&json!({"kind":"waza","task":{"kind":"sync","sync":sync}}))
                    .map_err(|_| "invalid")?;
            // A page can include 25 bodies of up to 32,000 Unicode code points.
            let out = Run {
                image: &client.image,
                cwd: client.cwd,
                env: client.env.clone(),
                args: &project.args("manage"),
                input: &input,
                single_process: false,
                timeout: Duration::from_secs(20),
            }
            .development_turn(|_| Ok(()), || true)
            .map_err(|_| "unavailable")?;
            let mut reply = parse_reply(out)?;
            if reply["device_id"] != project.device_id
                || reply["session_id"] != status["session_id"]
            {
                return Err("changed");
            }
            serde_json::from_value(reply["context"].take()).map_err(|_| "invalid")
        })?;
        if !fresh.current(dir) {
            return Err("changed");
        }
        Ok(fresh)
    }

    fn fetch(
        &self,
        project: &Project,
        mut read: impl FnMut(Value) -> Result<Page>,
    ) -> Result<Self> {
        let old = self.project.as_ref().is_some_and(|p| p.same(project));
        let ws = &project.workspace_id;
        let mut result = Self {
            project: Some(project.clone()),
            ..Default::default()
        };
        let mut after = String::new();
        let mut snapshot = String::new();
        let mut budget = 32usize << 20;
        loop {
            let mut req = json!({"workspace_id":ws});
            if old {
                let mut known = BTreeMap::new();
                for (id, item) in self
                    .rows
                    .range((
                        std::ops::Bound::Excluded(after.clone()),
                        std::ops::Bound::Unbounded,
                    ))
                    .take(25)
                {
                    known.insert(id, &item.revision);
                    if serde_json::to_vec(&known).map_err(|_| "invalid")?.len() > 1720 {
                        known.remove(id);
                        break;
                    }
                }
                req["known"] = json!(known);
            }
            if !after.is_empty() {
                req["after"] = json!(after);
                req["snapshot"] = json!(snapshot)
            }
            let page = read(req)?;
            if page.schema != 1
                || page.workspace_id != *ws
                || !digest(&page.snapshot)
                || (!snapshot.is_empty() && snapshot != page.snapshot)
                || page.items.len() > 25
                || page.next.is_some() && page.items.len() != 25
            {
                return Err("changed");
            }
            snapshot = page.snapshot;
            for mut row in page.items {
                if !valid(&row.id)
                    || row.id <= after
                    || row.version == 0
                    || row.revision.is_empty()
                    || row.revision.len() > 128
                    || row
                        .effect
                        .as_ref()
                        .is_some_and(|e| !valid(&e.id) || !digest(&e.sha256) || e.version == 0)
                {
                    return Err("invalid");
                }
                if row.title.is_none() && row.body.is_none() && old {
                    let prev = self
                        .rows
                        .get(&row.id)
                        .filter(|p| {
                            p.version == row.version
                                && p.revision == row.revision
                                && p.effect == row.effect
                        })
                        .ok_or("changed")?;
                    row = prev.clone();
                }
                let title = row.title.as_deref().ok_or("invalid")?;
                let body = row.body.as_deref().ok_or("invalid")?;
                if title.trim().is_empty()
                    || title.chars().count() > 160
                    || body.trim().is_empty()
                    || body.contains('\0')
                    || body.chars().count() > 32000
                {
                    return Err("invalid");
                }
                budget = budget
                    .checked_sub(body.len() + title.len() + 256)
                    .ok_or("limit")?;
                after = row.id.clone();
                result.rows.insert(row.id.clone(), row);
            }
            match page.next {
                None => return Ok(result),
                Some(n) if n == after => (),
                _ => return Err("changed"),
            }
        }
    }
}

#[derive(Default)]
pub struct Catalog {
    pub snapshot: Snapshot,
    pub library: Library,
}
impl Catalog {
    pub fn replace(&mut self, new: Snapshot) -> bool {
        if !self
            .snapshot
            .project
            .as_ref()
            .zip(new.project.as_ref())
            .is_some_and(|(a, b)| a.same(b))
        {
            self.library.clear()
        }
        let prompts = new
            .rows
            .values()
            .map(|p| Prompt {
                id: p.id.clone(),
                version: p.version,
                body: p.body.clone().unwrap_or_default(),
                effect: p.effect.clone(),
            })
            .collect();
        if !self.library.replace(new.workspace(), prompts) {
            *self = Self::default();
            return false;
        }
        self.snapshot = new;
        true
    }
    pub fn copy(&mut self, id: &str, version: u64, write: impl FnOnce(&str) -> bool) -> Result<()> {
        self.copy_to(id, version, None, write)
    }
    pub fn copy_to(
        &mut self,
        id: &str,
        version: u64,
        session: Option<String>,
        write: impl FnOnce(&str) -> bool,
    ) -> Result<()> {
        let row = self
            .snapshot
            .rows
            .get(id)
            .filter(|p| p.version == version)
            .ok_or("changed")?;
        if !write(row.body.as_deref().ok_or("changed")?) {
            return Err("clipboard");
        }
        if !self.library.copied(
            self.snapshot.workspace(),
            Some((id, version)),
            session,
            Instant::now(),
        ) {
            return Err("changed");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "01234567-1234-4234-8234-0123456789ab";
    fn row() -> Project {
        Project {
            device_id: ID.into(),
            project_id: ID.into(),
            workspace_id: ID.into(),
            origin: "https://example.test".into(),
            business_access: true,
            access_pending: false,
            use_device_flag: false,
            name: None,
        }
    }
    fn page() -> Page {
        Page {
            schema: 1,
            workspace_id: ID.into(),
            snapshot: "a".repeat(64),
            next: None,
            items: vec![Item {
                id: ID.into(),
                version: 1,
                title: Some("Title".into()),
                body: Some("  actual\nbody ".into()),
                revision: "r".into(),
                effect: None,
            }],
        }
    }
    #[test]
    fn delta_and_copy() {
        let s = Snapshot::default().fetch(&row(), |_| Ok(page())).unwrap();
        let again = s
            .fetch(&row(), |req| {
                assert_eq!(req["known"][ID], "r");
                let mut p = page();
                p.items[0].title = None;
                p.items[0].body = None;
                Ok(p)
            })
            .unwrap();
        let mut c = Catalog::default();
        assert!(c.replace(again));
        assert_eq!(c.snapshot.search("TIT").len(), 1);
        assert_eq!(c.snapshot.search("actual").len(), 1);
        assert!(c.copy(ID, 2, |_| panic!()).is_err());
        assert_eq!(c.copy(ID, 1, |_| false), Err("clipboard"));
        c.copy(ID, 1, |b| b == "  actual\nbody ").unwrap();
        assert!(
            c.replace(
                s.fetch(&row(), |_| {
                    let mut p = page();
                    p.items.clear();
                    Ok(p)
                })
                .unwrap()
            )
        );
        assert!(c.library.items().next().is_none())
    }
    #[test]
    fn reject_wrong_workspace_and_partial_pages() {
        let s = Snapshot::default();
        for i in 0..4 {
            assert!(
                s.fetch(&row(), |_| {
                    let mut p = page();
                    match i {
                        0 => p.workspace_id.clear(),
                        1 => p.next = Some(ID.into()),
                        2 => p.items[0].body = None,
                        _ => p.items.push(p.items[0].clone()),
                    };
                    Ok(p)
                })
                .is_err()
            )
        }
    }
}

#[test]
fn validate_parts_before_handoff() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use sha2::{Digest, Sha256};
    let raw = vec![42u8; 256 * 1024 + 1];
    let hash = format!("{:x}", Sha256::digest(&raw));
    let chunk = |i: usize| Part {
        size: raw.len(),
        sha256: hash.clone(),
        data: STANDARD.encode(raw.chunks(256 * 1024).nth(i).unwrap()),
    };
    assert_eq!(
        assemble(&hash, |i| {
            let mut p = chunk(i);
            p.data = p
                .data
                .as_bytes()
                .chunks(76)
                .map(|b| std::str::from_utf8(b).unwrap())
                .collect::<Vec<_>>()
                .join("\n");
            Ok(p)
        })
        .unwrap(),
        raw
    );
    assert_eq!(assemble(&hash, |i| Ok(chunk(i))).unwrap(), raw);
    assert!(
        assemble(&hash, |i| if i == 0 {
            Ok(chunk(i))
        } else {
            Err("restricted")
        })
        .is_err()
    );
    assert!(assemble(&hash, |_| Ok(chunk(1))).is_err());
    assert!(
        assemble(&hash, |i| Ok(Part {
            data: STANDARD.encode([99]),
            ..chunk(i)
        }))
        .is_err()
    );
    assert!(assemble(&"0".repeat(64), |i| Ok(chunk(i))).is_err());
}

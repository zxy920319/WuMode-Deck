//! In-memory Waza resolution. Call only for verified user submissions.
//! The caller owns submission deduplication and foreground/window validation.
use std::time::{Duration, Instant};
use unicode_normalization::UnicodeNormalization;

// One current browser registration per Windows profile. Only the pairing
// material and replay counter are persisted, never a prompt or a candidate.
fn pairing_db(dir: &std::path::Path) -> crate::Result<rusqlite::Connection> {
    let c = crate::store::control(dir)?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS waza_browser (slot INTEGER PRIMARY KEY CHECK(slot=1), sealed BLOB NOT NULL)")?;
    Ok(c)
}
pub fn browser_key(dir: &std::path::Path) -> crate::Result<Option<Vec<u8>>> {
    use rusqlite::OptionalExtension;
    let data: Option<Vec<u8>> = pairing_db(dir)?
        .query_row("SELECT sealed FROM waza_browser WHERE slot=1", [], |r| {
            r.get(0)
        })
        .optional()?;
    data.map(|b| crate::coordinator::local_data(*b"wumode-waza-browser-registration", &b, false))
        .transpose()
}
pub fn set_browser_key(dir: &std::path::Path, value: Option<&[u8]>) -> crate::Result<()> {
    let c = pairing_db(dir)?;
    if let Some(bytes) = value {
        let sealed =
            crate::coordinator::local_data(*b"wumode-waza-browser-registration", bytes, true)?;
        c.execute("INSERT OR REPLACE INTO waza_browser VALUES(1,?)", [sealed])?;
    } else {
        c.execute("DELETE FROM waza_browser", [])?;
    }
    Ok(())
}

const TTL: Duration = Duration::from_secs(300);
const BUDGET: Duration = Duration::from_millis(35);

#[derive(Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Effect {
    pub id: String,
    pub version: u64,
    pub sha256: String,
}

// Neither bodies nor session references should appear in Debug/logs.
#[derive(Clone)]
pub struct Prompt {
    pub id: String,
    pub version: u64,
    pub body: String,
    pub effect: Option<Effect>,
}

#[derive(Clone)]
struct Entry {
    item: Prompt,
    text: Vec<char>,
}

struct CopyIntent {
    at: Instant,
    session: Option<String>,
    // A known combo or unbound copy also suppresses exact child matches.
    entry: Option<Entry>,
}

#[derive(Default)]
pub struct Library {
    workspace: String,
    entries: Vec<Entry>,
    intent: Option<CopyIntent>,
}

pub struct Hit {
    pub id: String,
    pub version: u64,
    pub effect: Effect,
    pub edits: usize,
}

pub enum Resolution {
    Matched(Hit),
    Skip,
    TimedOut,
}

fn normalized(input: &str) -> impl Iterator<Item = char> + '_ {
    let mut chars = input.chars().peekable();
    std::iter::from_fn(move || match chars.next()? {
        '\r' => {
            chars.next_if_eq(&'\n');
            Some('\n')
        }
        c => Some(c),
    })
    .nfc()
}

fn exact(text: &[char], message: &[char]) -> bool {
    message.starts_with(text) && matches!(message.get(text.len()), None | Some('\n'))
}

impl Library {
    /// Replace a complete authorized snapshot, never an individual page.
    pub fn replace(&mut self, workspace: &str, prompts: Vec<Prompt>) -> bool {
        let mut ids = std::collections::HashSet::new();
        if workspace.is_empty()
            || prompts.iter().any(|p| {
                p.id.is_empty()
                    || p.version == 0
                    || p.body.trim().is_empty()
                    || p.body.chars().count() > 32000
                    || !ids.insert(&p.id)
            })
        {
            self.clear();
            return false;
        }
        if self.workspace != workspace {
            self.clear();
            self.workspace = workspace.to_owned();
        }
        let entries: Vec<_> = prompts
            .into_iter()
            .map(|item| Entry {
                text: normalized(&item.body).collect(),
                item,
            })
            .collect();
        if let Some(copy) = &mut self.intent
            && let Some(old) = &copy.entry
            && !entries.iter().any(|e| {
                e.item.id == old.item.id
                    && e.item.effect == old.item.effect
                    && (e.item.version > old.item.version
                        || (e.item.version == old.item.version && e.item.body == old.item.body))
            })
        {
            copy.entry = None;
        }
        self.entries = entries;
        true
    }

    /// Revoke, disconnect, switch or quit. No persistent prompt store.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn items(&self) -> impl Iterator<Item = &Prompt> {
        self.entries.iter().map(|entry| &entry.item)
    }

    /// Only call after successful clipboard write. None denotes a known combo.
    pub fn copied(
        &mut self,
        workspace: &str,
        item: Option<(&str, u64)>,
        session: Option<String>,
        now: Instant,
    ) -> bool {
        if self.workspace.is_empty() || workspace != self.workspace {
            return false;
        }
        let entry = if let Some((id, version)) = item {
            let Some(entry) = self
                .entries
                .iter()
                .find(|e| e.item.id == id && e.item.version == version)
            else {
                return false;
            };
            entry.item.effect.as_ref().map(|_| entry.clone())
        } else {
            None
        };
        self.intent = Some(CopyIntent {
            at: now,
            session,
            entry,
        });
        true
    }

    /// Ending a browser pairing must not discard a newer picker copy.
    pub fn forget_copy(&mut self, at: Instant) {
        if self.intent.as_ref().is_some_and(|c| c.at == at) {
            self.intent = None;
        }
    }

    pub fn expire(&mut self, now: Instant) {
        if self
            .intent
            .as_ref()
            .is_some_and(|c| now.saturating_duration_since(c.at) >= TTL)
        {
            self.intent = None;
        }
    }

    pub fn resolve(
        &mut self,
        workspace: &str,
        session: &str,
        submitted: &str,
        allow_edits: bool,
        now: Instant,
    ) -> Resolution {
        self.expire(now);
        if workspace != self.workspace || self.workspace.is_empty() || session.is_empty() {
            return Resolution::Skip;
        }
        let candidate = match &self.intent {
            Some(c)
                if now < c.at
                    || c.session.as_deref().is_some_and(|s| s != session)
                    || c.entry.is_none() =>
            {
                return Resolution::Skip;
            }
            Some(c) => c.entry.as_ref(),
            None => None,
        };
        let longest = self
            .entries
            .iter()
            .map(|e| e.text.len())
            .chain(candidate.map(|e| e.text.len()))
            .max()
            .unwrap_or(0);
        // No work proportional to a long appended plan.
        let message: Vec<_> = normalized(submitted)
            .take(longest + longest / 5 + 1)
            .collect();
        let mut exacts: Vec<_> = self
            .entries
            .iter()
            .filter(|e| exact(&e.text, &message))
            .collect();
        if let Some(c) = candidate {
            exacts.retain(|e| e.item.id != c.item.id);
            if exact(&c.text, &message) {
                exacts.push(c)
            }
        }
        let (entry, edits) = if let Some(len) = exacts.iter().map(|e| e.text.len()).max() {
            exacts.retain(|e| e.text.len() == len);
            match candidate {
                Some(c) if exacts.iter().any(|e| e.item.id == c.item.id) => (c, 0),
                None if exacts.len() == 1 => (exacts[0], 0),
                _ => return Resolution::Skip,
            }
        } else if let Some(c) = candidate
            && allow_edits
            && c.text.len() >= 20
        {
            match distance(&c.text, &message, BUDGET) {
                Ok(Some(d)) => (c, d),
                Ok(None) => return Resolution::Skip,
                Err(()) => return Resolution::TimedOut,
            }
        } else {
            return Resolution::Skip;
        };
        let Some(effect) = entry.item.effect.clone() else {
            return Resolution::Skip;
        };
        let hit = Hit {
            id: entry.item.id.clone(),
            version: entry.item.version,
            effect,
            edits,
        };
        self.intent = None;
        Resolution::Matched(hit)
    }
}

// Banded Levenshtein wavefront. At edit cost d, each diagonal k = y-x
// stores the furthest reachable body offset x after extending equal runs.
// The first path consuming the body minimizes edits over all prefixes:
// |k| <= d <= floor(N/5) already imposes both prefix-length bounds.
fn distance(body: &[char], msg: &[char], budget: Duration) -> Result<Option<usize>, ()> {
    let start = Instant::now();
    let limit = body.len() / 5;
    if msg.len() < body.len() - limit {
        return Ok(None);
    }
    if msg.starts_with(body) {
        return Ok(Some(0));
    }
    let msg = &msg[..msg.len().min(body.len() + limit)];
    let center = limit + 1;
    let mut prev = vec![-1isize; 2 * limit + 3];
    let mut next = prev.clone();
    for d in 0..=limit {
        if start.elapsed() >= budget {
            return Err(());
        }
        for i in center - d..=center + d {
            if i % 128 == 0 && start.elapsed() >= budget {
                return Err(());
            }
            let k = i as isize - center as isize;
            let mut x = if d == 0 {
                0
            } else {
                // Insertion, substitution, deletion respectively.
                let mut best = prev[i - 1];
                for v in [prev[i], prev[i + 1]] {
                    if v >= 0 {
                        best = best.max(v + 1)
                    }
                }
                best
            };
            let mut y = x + k;
            if x < 0 || y < 0 || y > msg.len() as isize {
                next[i] = -1;
                continue;
            }
            while (x as usize) < body.len()
                && (y as usize) < msg.len()
                && body[x as usize] == msg[y as usize]
            {
                x += 1;
                y += 1;
                if x % 1024 == 0 && start.elapsed() >= budget {
                    return Err(());
                }
            }
            if x as usize == body.len() {
                return Ok(Some(d));
            }
            next[i] = x;
        }
        std::mem::swap(&mut prev, &mut next);
    }
    Ok(None)
}

#[cfg(test)]
mod tests;

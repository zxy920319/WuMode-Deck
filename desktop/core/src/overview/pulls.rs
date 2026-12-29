//! Explicit GitHub.com lookup. No local workspace data, credentials, or search
//! strings from the webview are sent to gh. Each run replaces the entire snapshot.
use crate::scan::{links, local_directory, open};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const GH: &str = r"C:\Program Files\GitHub CLI\gh.exe";
const UNAVAILABLE: &str = "无法核验 GitHub CLI 或登录状态，请检查安装、授权与网络后重试";
const FIELDS: &str = r#"fragment Item on PullRequest {
 number title createdAt updatedAt state isDraft reviewDecision mergeable mergeStateStatus headRefOid headRefName
 repository {id nameWithOwner}
 headRepository {nameWithOwner}
 author {__typename login}
 labels(first:20) { nodes {name} }
 commits(last:1) { nodes {commit {statusCheckRollup {state}}} }
}"#;
// Search is indexed and capped. Enumerate repositories (including private
// ones visible to this login) and authored PRs via their direct connections.
const REPOS: &str = r#"query($after:String){viewer{id login
 repositories(first:30,ownerAffiliations:[OWNER], after:$after){
 totalCount pageInfo{hasNextPage endCursor}
 nodes{id pullRequests(states:OPEN,first:5){
 totalCount pageInfo{hasNextPage endCursor} nodes{...Item}}}}}}"#;
const MORE: &str = r#"query($after:String,$repo:ID!){viewer{id login}
 node(id:$repo){... on Repository{id pullRequests(first:50,states:OPEN,after:$after){
 totalCount pageInfo{hasNextPage endCursor} nodes{...Item}}}}}"#;
const AUTHORED: &str = r#"query($after:String){viewer{id login
 pullRequests(first:50,states:OPEN,after:$after){
 totalCount pageInfo{hasNextPage endCursor} nodes{...Item}}}}"#;
const REVIEWS: &str = r#"query($after:String){viewer{id login}
 search(type:ISSUE,query:"is:pr is:open review-requested:@me",first:50,after:$after){
 totalCount:issueCount pageInfo{hasNextPage endCursor} nodes{...Item}}}"#;
const VERIFY: &str = "query{viewer{id login}}";
const PROJECT: &str = r#"query($owner:String!,$name:String!,$after:String){
 viewer{id login}
 repository(owner:$owner,name:$name){
 id nameWithOwner pullRequests(states:OPEN,first:50,after:$after){
 totalCount pageInfo{hasNextPage endCursor}
 nodes{...Item reviewRequests(first:50){pageInfo{hasNextPage} nodes{requestedReviewer{... on User{id}}}}}}}}"#;

const REPOSITORY_ID: &str = "query($owner:String!,$name:String!){repository(owner:$owner,name:$name){databaseId nameWithOwner}}";

pub(crate) fn repository_id(name: &str, pin: Option<[u8; 32]>) -> Option<u64> {
    let _pins = verified_cli(pin).ok()?;
    let (owner, repo) = name.split_once('/')?;
    let result = call(
        REPOSITORY_ID,
        json!({"owner":owner,"name":repo}),
        Instant::now() + Duration::from_secs(8),
    )?;
    let r = &result["repository"];
    r["nameWithOwner"]
        .as_str()?
        .eq_ignore_ascii_case(name)
        .then(|| r["databaseId"].as_u64())
        .flatten()
}

fn call(query: &str, vars: Value, deadline: Instant) -> Option<Value> {
    if Instant::now() >= deadline {
        return None;
    }
    let body = serde_json::to_vec(&json!({
        "query": if query == VERIFY || query == REPOSITORY_ID {query.to_owned()} else {format!("{query} {FIELDS}")},
        "variables": vars
    }))
    .ok()?;
    let mut cmd = Command::new(GH);
    cmd.current_dir(Path::new(GH).parent()?)
        .env_clear()
        .creation_flags(0x08000000);
    for name in [
        "SystemRoot",
        "USERPROFILE",
        "APPDATA",
        "LOCALAPPDATA",
        "TEMP",
        "TMP",
    ] {
        if let Some(value) = std::env::var_os(name) {
            cmd.env(name, value);
        }
    }
    let mut child = cmd
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .args(["api", "--hostname", "github.com", "graphql", "--input", "-"])
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.take(2_097_153).read_to_end(&mut bytes).ok()?;
        (bytes.len() <= 2_097_152).then_some(bytes)
    });
    let sent = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(&body).is_ok());
    let ok = loop {
        if sent && Instant::now() < deadline {
            match child.try_wait() {
                Ok(Some(s)) => break s.success(),
                Ok(None) => {
                    std::thread::sleep(Duration::from_millis(30));
                    continue;
                }
                Err(_) => {}
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        break false;
    };
    let bytes = reader.join().ok()??;
    if !ok {
        return None;
    }
    let mut response: Value = serde_json::from_slice(&bytes).ok()?;
    response["errors"]
        .is_null()
        .then(|| response["data"].take())
}

pub fn query(_dir: &Path, pin: Option<[u8; 32]>) -> Result<Value, String> {
    load(pin, false)
}

/// Separate explicit action: include repositories the current user can
/// access as a collaborator or organization member.
pub fn query_shared(_dir: &Path, pin: Option<[u8; 32]>) -> Result<Value, String> {
    load(pin, true)
}

/// Never submit a webview-provided string as a repository to gh. Re-read
/// the locally authorized trees and use only their validated GitHub origin.
pub fn query_project(dir: &Path, pin: Option<[u8; 32]>, key: &str) -> Result<Value, String> {
    let trees = super::trees::query(dir)?;
    let repo = trees["items"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|row| row["project"] == key && row["error"].is_null())
        .and_then(|row| row["github"].as_str())
        .filter(|repo| *repo == key)
        .ok_or("当前项目没有可核实的 GitHub 来源，请核对项目或选择全部项目")?;
    let _pins = verified_cli(pin)?;
    let until = Instant::now() + Duration::from_secs(40);
    scoped(repo, |q, v| {
        call(q, v, until.min(Instant::now() + Duration::from_secs(15)))
    })
}

fn scoped(
    repo: &str,
    mut fetch: impl FnMut(&str, Value) -> Option<Value>,
) -> Result<Value, String> {
    let (owner, name) = repo.split_once('/').ok_or(UNAVAILABLE)?;
    let mut snapshot = Snapshot::default();
    let mut cursor = Value::Null;
    for page in 0..100 {
        let data =
            fetch(PROJECT, json!({"owner":owner,"name":name,"after":cursor})).ok_or(UNAVAILABLE)?;
        snapshot.verify(&data)?;
        let r = &data["repository"];
        let id = r["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(UNAVAILABLE)?;
        if !r["nameWithOwner"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case(repo))
            || (page > 0 && !snapshot.repositories.contains(id))
        {
            return Err("仓库身份已变化，请重新核对".into());
        }
        snapshot.repositories.insert(id.to_owned());
        let pr = &r["pullRequests"];
        let before = snapshot.rows.len();
        for row in pr["nodes"].as_array().ok_or(UNAVAILABLE)? {
            if row["repository"]["nameWithOwner"] != r["nameWithOwner"] {
                return Err("仓库身份已变化，请重新核对".into());
            }
            let reviews = &row["reviewRequests"];
            let requested = reviews["nodes"].as_array().is_some_and(|rows| {
                rows.iter()
                    .any(|r| r["requestedReviewer"]["id"] == snapshot.viewer["id"])
            });
            snapshot.partial |= reviews["pageInfo"]["hasNextPage"] == true;
            if snapshot.add(row, requested, Some(id)).is_none() {
                snapshot.partial = true;
            }
        }
        let info = &pr["pageInfo"];
        if info["hasNextPage"] != true {
            snapshot.partial |= info["hasNextPage"] != false
                || pr["totalCount"].as_u64() != Some(snapshot.rows.len() as u64);
            break;
        }
        let next = &info["endCursor"];
        if page == 99
            || before == snapshot.rows.len()
            || *next == cursor
            || next.as_str().is_none_or(|v| v.is_empty() || v.len() > 1024)
        {
            snapshot.partial = true;
            break;
        }
        cursor = next.clone();
    }
    snapshot.verify(&fetch(VERIFY, json!({})).ok_or(UNAVAILABLE)?)?;
    Ok(snapshot.finish())
}

fn verified_cli(pin: Option<[u8; 32]>) -> Result<(Vec<std::fs::File>, std::fs::File), String> {
    let path = Path::new(GH);
    let pin = pin.ok_or(UNAVAILABLE)?;
    let _parent = local_directory(path.parent().ok_or(UNAVAILABLE)?).map_err(|_| UNAVAILABLE)?;
    let mut file = open(path, false).map_err(|_| UNAVAILABLE)?;
    if links(&file).ok() != Some(1)
        || file.metadata().map_err(|_| UNAVAILABLE)?.len() > 128 * 1024 * 1024
    {
        return Err(UNAVAILABLE.into());
    }
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).map_err(|_| UNAVAILABLE)?;
    if hash.finalize()[..] != pin {
        return Err(UNAVAILABLE.into());
    }
    Ok((_parent, file))
}

fn load(pin: Option<[u8; 32]>, shared: bool) -> Result<Value, String> {
    let _pins = verified_cli(pin)?;
    let start = Instant::now();
    let mut snapshot = collect(|q, v| {
        let limit = if q == VERIFY { 50 } else { 40 };
        let deadline =
            (start + Duration::from_secs(limit)).min(Instant::now() + Duration::from_secs(15));
        if shared && q == REPOS {
            call(
                &REPOS.replace("[OWNER]", "[OWNER,COLLABORATOR,ORGANIZATION_MEMBER]"),
                v,
                deadline,
            )
        } else {
            call(q, v, deadline)
        }
    })?;
    snapshot["shared"] = json!(shared);
    if shared {
        snapshot["scope"] = json!(format!(
            "{}:shared",
            snapshot["scope"].as_str().ok_or(UNAVAILABLE)?
        ));
    }
    Ok(snapshot)
}

#[derive(Default)]
struct Snapshot {
    viewer: Value,
    repositories: HashSet<String>,
    rows: BTreeMap<String, Value>,
    partial: bool,
}
impl Snapshot {
    fn verify(&mut self, data: &Value) -> Result<(), String> {
        let v = &data["viewer"];
        let id = v["id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(UNAVAILABLE)?;
        let login = v["login"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or(UNAVAILABLE)?;
        let identity = json!({"id":id,"login":login});
        if !self.viewer.is_null() && self.viewer != identity {
            return Err("GitHub 账号已切换，请重新加载".into());
        }
        self.viewer = identity;
        Ok(())
    }
    fn add(&mut self, p: &Value, review: bool, repo: Option<&str>) -> Option<String> {
        let repo_id = p["repository"]["id"].as_str().filter(|s| !s.is_empty())?;
        if repo.is_some_and(|r| r != repo_id) {
            return None;
        }
        let name = p["repository"]["nameWithOwner"].as_str()?;
        let number = p["number"].as_u64()?;
        let url = format!("https://github.com/{name}/pull/{number}");
        if !super::github_pr(&url) {
            return None;
        }
        let id = format!("github.com:{repo_id}:{number}");
        if p["state"] != "OPEN" {
            self.rows.remove(&id);
            return None;
        }
        let time = OffsetDateTime::parse(p["updatedAt"].as_str()?, &Rfc3339)
            .ok()?
            .unix_timestamp();
        let title = p["title"].as_str()?;
        let author = p["author"]["login"].as_str().unwrap_or("");
        let bot = p["author"]["__typename"] == "Bot" || author.ends_with("[bot]");
        let mine = !author.is_empty() && p["author"]["login"] == self.viewer["login"];
        // A PR's author is not necessarily the actor on the most recent update.
        let actor = if p["createdAt"] != p["updatedAt"] || author.is_empty() {
            "未知"
        } else if bot {
            "自动化"
        } else if mine {
            "本人"
        } else if p["author"]["__typename"] == "User" {
            "其他人"
        } else {
            "未知"
        };
        let security = |s: &str| {
            let lower = s.to_ascii_lowercase();
            ["security", "cve-", "ghsa-", "安全更新", "漏洞"]
                .iter()
                .any(|needle| lower.contains(needle))
        };
        let alert = security(title)
            || p["labels"]["nodes"].as_array().is_some_and(|labels| {
                labels
                    .iter()
                    .any(|l| security(l["name"].as_str().unwrap_or("")))
            });
        let previous = self.rows.get(&id);
        let requested = review || previous.is_some_and(|row| row["requested"] == true);
        let checks = &p["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["state"];
        let row = json!({
            "id":id,"ref":id,"repo":name,"project":name,"number":number,"url":url,"time":time,
            "title":title,"author":author,"actor":actor,"bot":bot,"security":alert,"mine":mine,"requested":requested,
            "draft":p["isDraft"],"review":p["reviewDecision"],"checks":checks,"mergeable":p["mergeable"],"mergeState":p["mergeStateStatus"],
            "head":p["headRefOid"],"headRepo":p["headRepository"]["nameWithOwner"],"headBranch":p["headRefName"]
        });
        self.rows.insert(id.clone(), row);
        Some(id)
    }
    fn finish(self) -> Value {
        let mut items: Vec<_> = self.rows.into_values().collect();
        items.sort_by_key(|r| std::cmp::Reverse(r["time"].as_i64()));
        let events: Vec<_> = items
            .iter()
            .map(|r| {
                json!({
                    "id":format!("{}:{}",r["id"].as_str().unwrap_or(""),r["time"]),
                    "ref":r["id"],"project":r["project"],"time":r["time"],
                    "title":format!("PR #{} · {}",r["number"],r["title"].as_str().unwrap_or("")),
                    "actor":r["actor"],"detail":"开放 PR 最近更新"
                })
            })
            .collect();
        json!({"scope":format!("github.com:{}",self.viewer["id"].as_str().unwrap_or("")),
            "login":self.viewer["login"],"repoCount":self.repositories.len(),
            "partial":self.partial,"items":items,"events":events})
    }
}

// Each connection has its own cursor. Resume overflowing repositories even
// when another repository or a search page cannot currently be read.
fn collect(mut fetch: impl FnMut(&str, Value) -> Option<Value>) -> Result<Value, String> {
    let mut s = Snapshot::default();
    let mut pages = VecDeque::from(
        [REPOS, AUTHORED, REVIEWS].map(|kind| (kind, None, Value::Null, HashSet::new())),
    );
    let mut remaining = 100;
    let mut pages_read = 0;
    while let Some((kind, repo, mut cursor, mut seen)) = pages.pop_front() {
        let mut expected = None;
        loop {
            if remaining == 0 {
                s.partial = true;
                break;
            }
            remaining -= 1;
            let mut vars = json!({"after":cursor});
            if kind == MORE {
                vars["repo"] = json!(repo);
            }
            let Some(data) = fetch(kind, vars) else {
                s.partial = true;
                break;
            };
            s.verify(&data)?;
            let conn = match kind {
                REPOS => &data["viewer"]["repositories"],
                AUTHORED => &data["viewer"]["pullRequests"],
                REVIEWS => &data["search"],
                _ => &data["node"]["pullRequests"],
            };
            let Some(nodes) = conn["nodes"].as_array() else {
                s.partial = true;
                break;
            };
            pages_read += 1;
            let count = conn["totalCount"].as_u64();
            if count.is_none() || expected.is_some() && count != expected {
                s.partial = true;
            }
            expected = count;
            let old = seen.len();
            for node in nodes {
                if kind == REPOS {
                    let Some(id) = node["id"].as_str().filter(|s| !s.is_empty()) else {
                        s.partial = true;
                        continue;
                    };
                    s.repositories.insert(id.to_owned());
                    seen.insert(id.to_owned());
                    let pr = &node["pullRequests"];
                    if let Some(rows) = pr["nodes"].as_array() {
                        let unique: HashSet<_> = rows
                            .iter()
                            .filter_map(|row| s.add(row, false, Some(id)))
                            .collect();
                        s.partial |= unique.len() != rows.len();
                        let end = &pr["pageInfo"]["endCursor"];
                        if pr["pageInfo"]["hasNextPage"] == true
                            && end
                                .as_str()
                                .is_some_and(|s| !s.is_empty() && s.len() <= 1024)
                        {
                            pages.push_back((MORE, Some(id.to_owned()), end.clone(), unique));
                        } else if pr["pageInfo"]["hasNextPage"] != false
                            || pr["totalCount"].as_u64() != Some(unique.len() as u64)
                        {
                            s.partial = true;
                        }
                    } else {
                        s.partial = true;
                    }
                } else if let Some(id) = s.add(node, kind == REVIEWS, repo.as_deref()) {
                    seen.insert(id);
                } else {
                    s.partial = true;
                }
            }
            let info = &conn["pageInfo"];
            if info["hasNextPage"] != true {
                s.partial |= info["hasNextPage"] != false || expected != Some(seen.len() as u64);
                break;
            }
            let next = &info["endCursor"];
            if seen.len() == old
                || next.as_str().is_none_or(|v| v.is_empty() || v.len() > 1024)
                || next == &cursor
            {
                s.partial = true;
                break;
            }
            cursor = next.clone();
        }
    }
    let check = fetch(VERIFY, json!({})).ok_or(UNAVAILABLE)?;
    s.verify(&check)?;
    if pages_read == 0 {
        return Err(UNAVAILABLE.into());
    }
    Ok(s.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn page(rows: Vec<Value>, more: bool) -> Value {
        json!({"totalCount":rows.len()+usize::from(more),"nodes":rows,"pageInfo":{"hasNextPage":more,"endCursor":"next"}})
    }
    fn viewer() -> Value {
        json!({"viewer":{"id":"subject","login":"me","repositories":page(vec![],false),"pullRequests":page(vec![],false)},"search":page(vec![],false)})
    }
    fn pull(id: &str, repo: &str, n: u64) -> Value {
        json!({"repository":{"id":id,"nameWithOwner":repo},"number":n,"state":"OPEN","title":"Test PR","isDraft":false,
          "mergeable":"UNKNOWN","updatedAt":"2026-01-02T03:04:05Z","author":{"login":"me","__typename":"User"}})
    }
    #[test]
    fn scoped_reads_never_fan_out_or_accept_other_repositories() {
        for mismatch in [false, true] {
            let result = scoped("me/new", |q, vars| {
                let mut data = viewer();
                if q == VERIFY {
                    return Some(data);
                }
                assert_eq!(q, PROJECT);
                assert_eq!(vars["owner"], "me");
                assert_eq!(vars["name"], "new");
                let name = if mismatch { "me/other" } else { "me/new" };
                let first = vars["after"].is_null();
                let mut row = pull("1", name, if first { 1 } else { 2 });
                if first {
                    row["reviewRequests"] =
                        json!({"nodes":[{"requestedReviewer":{"id":"subject"}}]});
                }
                let mut connection = page(vec![row], first);
                connection["totalCount"] = json!(2);
                data["repository"] =
                    json!({"id":"1","nameWithOwner":"me/new","pullRequests":connection});
                Some(data)
            });
            if mismatch {
                assert!(result.is_err());
            } else {
                let data = result.unwrap();
                assert_eq!(data["items"].as_array().unwrap().len(), 2);
                assert_eq!(
                    data["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|p| p["requested"] == true)
                        .count(),
                    1
                );
                assert_eq!(data["partial"], false);
            }
        }
    }
    #[test]
    fn scoped_reads_discard_results_if_the_account_changes_after_the_page() {
        let result = scoped("me/new", |query, _| {
            let mut data = viewer();
            if query == VERIFY {
                data["viewer"]["id"] = json!("different");
            } else {
                assert_eq!(query, PROJECT);
                data["repository"] = json!({
                    "id":"1","nameWithOwner":"me/new",
                    "pullRequests":{"nodes":[],"totalCount":0,"pageInfo":{"hasNextPage":false}}
                });
            }
            Some(data)
        });
        assert!(result.unwrap_err().contains("账号已切换"));
    }
    #[test]
    fn stable_ids_roles_overflow_and_partial_failure() {
        let row = pull("1", "me/new", 1);
        let run = |fail: bool| {
            collect(|q,v|{
            let mut r=viewer();
            match q{
                REPOS if v["after"].is_null()=>r["viewer"]["repositories"]=page(vec![json!({"id":"1","pullRequests":page(vec![pull("1","me/old",1)],true)})],true),
                REPOS=>{
                    assert_eq!(v["after"],"next");
                    r["viewer"]["repositories"]=page(vec![json!({"id":"2","pullRequests":page(vec![pull("2","me/other",1)],false)})],false);
                    r["viewer"]["repositories"]["totalCount"]=json!(2);
                }
                MORE=>{
                    assert_eq!(v,json!({"repo":"1","after":"next"}));
                    if fail{return None;}
                    r["node"]["pullRequests"]=page(vec![pull("1","me/new",2)],false);
                    r["node"]["pullRequests"]["totalCount"]=json!(2);
                }
                AUTHORED=>r["viewer"]["pullRequests"]=page(vec![row.clone(),pull("3","other/ext",9)],false),
                REVIEWS=>r["search"]=page(vec![row.clone()],false),
                _=>{}
            }
            Some(r)
        }).unwrap()
        };
        let data = run(false);
        assert_eq!(data["partial"], false);
        assert_eq!(data["repoCount"], 2);
        assert_eq!(data["events"].as_array().unwrap().len(), 4);
        let first = &data["items"][0];
        assert_eq!(first["requested"], true);
        assert_eq!(first["mine"], true);
        assert_eq!(first["url"], "https://github.com/me/new/pull/1");
        assert!(first["checks"].is_null());
        let interrupted = run(true);
        assert_eq!(interrupted["partial"], true);
        assert_eq!(interrupted["items"].as_array().unwrap().len(), 3);
    }
    #[test]
    fn revoke_switch_close_and_no_results() {
        for denied in [true, false] {
            assert!(
                collect(|q, _| {
                    let mut r = viewer();
                    if q == VERIFY {
                        if denied {
                            return None;
                        }
                        r["viewer"]["id"] = json!("new");
                    }
                    Some(r)
                })
                .is_err()
            );
        }
        let empty = collect(|_, _| Some(viewer())).unwrap();
        assert_eq!(empty["partial"], false);
        assert_eq!(empty["items"], json!([]));
        assert!(collect(|q, _| (q == VERIFY).then(viewer)).is_err());
        let mut s = Snapshot::default();
        let mut item = pull("1", "me/repo", 1);
        assert!(s.add(&item, false, None).is_some());
        item["state"] = json!("MERGED");
        assert!(s.add(&item, false, None).is_none());
        assert!(s.rows.is_empty());
    }
    #[test]
    fn bot_updates_are_counted_and_security_hints_preserved() {
        let mut s = Snapshot::default();
        for n in 1..=32 {
            let mut p = pull("1", "me/project", n);
            if n <= 30 {
                p["author"] = json!({"__typename":"Bot","login":"dependabot"});
            }
            if n == 1 {
                p["labels"] = json!({"nodes":[{"name":"Security"}]});
            }
            assert!(s.add(&p, false, None).is_some());
        }
        assert_eq!(s.rows.len(), 32);
        assert_eq!(s.rows.values().filter(|v| v["bot"] == true).count(), 30);
        assert_eq!(s.rows.values().filter(|v| v["security"] == true).count(), 1);
    }
    #[test]
    fn attribute_only_creation_events() {
        let mut s = Snapshot::default();
        s.verify(&viewer()).unwrap();
        let mut p = pull("1", "me/project", 1);
        let id = s.add(&p, false, None).unwrap();
        assert_eq!(s.rows[&id]["actor"], "未知");
        p["createdAt"] = p["updatedAt"].clone();
        s.add(&p, false, None).unwrap();
        assert_eq!(s.rows[&id]["actor"], "本人");
        p["author"]["__typename"] = json!("Bot");
        p["author"]["login"] = json!("bot");
        s.add(&p, false, None).unwrap();
        assert_eq!(s.rows[&id]["actor"], "自动化");
    }
    #[test]
    #[ignore = "explicit read-only GitHub.com test including shared repositories"]
    fn shared_repositories() {
        let pin = Sha256::digest(std::fs::read(GH).unwrap()).into();
        let result = query_shared(Path::new("."), Some(pin)).unwrap();
        assert_eq!(result["shared"], true);
        assert!(result["scope"].as_str().unwrap().ends_with(":shared"));
        eprintln!(
            "shared scope repos={} PRs={} partial={}",
            result["repoCount"],
            result["items"].as_array().unwrap().len(),
            result["partial"]
        );
        assert_eq!(result["partial"], false);
    }
    #[test]
    #[ignore = "explicit read-only GitHub.com test using the current gh login"]
    fn current_account() {
        let pin = Sha256::digest(std::fs::read(GH).unwrap()).into();
        let result = query(Path::new("."), Some(pin)).unwrap();
        let rows = result["items"].as_array().unwrap();
        eprintln!(
            "repos={} items={} mine={} reviews={} bots={} partial={}",
            result["repoCount"],
            rows.len(),
            rows.iter().filter(|r| r["mine"] == true).count(),
            rows.iter().filter(|r| r["requested"] == true).count(),
            rows.iter().filter(|r| r["bot"] == true).count(),
            result["partial"]
        );
        assert_eq!(result["partial"], false);
        assert_eq!(result["events"].as_array().unwrap().len(), rows.len());
    }
}

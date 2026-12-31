//! Manual, single-root inventory. Paths never round-trip through the webview.
//! Preorder spans let a directory selection cover any number of pages.
use super::*;
use crate::{Grant, scan, store};
const PAGE: usize = 80;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Folder,
    File,
    Link,
    Checkout,
    Orphan,
    Missing,
    Keep,
}
impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Folder => "目录",
            Self::File => "文件",
            Self::Link => "仅链接",
            Self::Checkout => "关联工作树",
            Self::Missing => "失效登记",
            Self::Orphan => "失效工作树",
            Self::Keep => "保留",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Stamp {
    id: [u32; 3],
    written: u64,
    len: u64,
    attr: u32,
}
fn stamp(h: &File) -> crate::Result<Stamp> {
    let m = h.metadata()?;
    Ok(Stamp {
        id: identity(h)?,
        written: m.last_write_time(),
        len: m.len(),
        attr: m.file_attributes(),
    })
}
fn handle(path: &Path, remove: bool) -> crate::Result<File> {
    let mut opts = File::options();
    opts.access_mode(FILE_READ_ATTRIBUTES | if remove { DELETE } else { 0 })
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
    if remove {
        opts.share_mode(0);
    } else {
        opts.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
    }
    Ok(opts.open(path)?)
}
struct Node {
    name: String,
    parent: usize,
    end: usize,
    children: Vec<usize>,
    kind: Kind,
    stamp: Stamp,
    size: u64,
    partial: bool,
    selected: bool,
    reason: &'static str,
}
#[derive(Default)]
pub struct Batch {
    root: PathBuf,
    nodes: Vec<Node>,
    repos: BTreeMap<usize, PathBuf>,
    rules: Vec<Value>,
    state: PathBuf,
}
impl Batch {
    pub fn open(state: &Path, id: i64, live: impl Fn() -> bool) -> crate::Result<Self> {
        let ranges = store::ranges(state, id)?;
        if id <= 0 || ranges.len() != 1 {
            return Err("请选择单个盘点目录".into());
        }
        let g = Grant::inventory(Path::new(&ranges[0]), state, &[], false)?;
        let saved: Vec<u8> =
            control(state)?
                .query_row("SELECT scope FROM baselines WHERE id=?", [id], |r| r.get(0))?;
        if g.scope()? != saved && g.quick()?.index_scope()? != saved {
            return Err("范围已变化，请重新盘点".into());
        }
        let root = checked_dir(Path::new(&ranges[0]))?;
        Self::inspect(state, &root, &live)
    }
    fn inspect(state: &Path, root: &Path, live: &impl Fn() -> bool) -> crate::Result<Self> {
        let c = db(state)?;
        let mut rules = load(&c, "p")?;
        rules.extend(load(&c, "h")?);
        let mut b = Self {
            root: root.into(),
            state: norm(&real(state)?),
            rules,
            ..Self::default()
        };
        let project = root.ancestors().skip(1).any(|p| p.join(".git").exists());
        b.visit(root, 0, project, false, live)?;
        Ok(b)
    }
    fn path(&self, mut i: usize) -> PathBuf {
        let mut names = vec![];
        while i != 0 {
            names.push(&self.nodes[i].name);
            i = self.nodes[i].parent;
        }
        let mut p = self.root.clone();
        p.extend(names.into_iter().rev());
        p
    }
    fn push(&mut self, parent: usize, name: String) -> usize {
        let i = self.nodes.len();
        self.nodes.push(Node {
            name,
            parent,
            end: i + 1,
            children: vec![],
            kind: Kind::Keep,
            stamp: Stamp::default(),
            size: 0,
            partial: false,
            selected: false,
            reason: "",
        });
        if i > 0 {
            self.nodes[parent].children.push(i)
        }
        i
    }
    fn visit(
        &mut self,
        p: &Path,
        parent: usize,
        project: bool,
        in_tree: bool,
        live: &impl Fn() -> bool,
    ) -> crate::Result<()> {
        if !live() {
            return Err("已取消".into());
        }
        let n = name(p);
        let i = self.push(parent, n.to_owned());
        let keep = |b: &mut Self, why| {
            b.nodes[i].reason = why;
            b.nodes[i].partial = true;
            Ok(())
        };
        if i != 0
            && (n.is_empty()
                || scan::private(n)
                || excluded(n)
                || n.starts_with(".env")
                || matches!(
                    n.to_ascii_lowercase().as_str(),
                    "credentials" | "secrets" | "private" | "私人素材"
                )
                || norm(p) == self.state)
        {
            return keep(self, "受保护的位置");
        }
        let Ok(h) = handle(p, false) else {
            return keep(self, "占用或无权读取");
        };
        let Ok(s) = stamp(&h) else {
            return keep(self, "无法核实身份");
        };
        self.nodes[i].stamp = s;
        if self.rules.iter().any(|r| {
            r["real"]
                .as_str()
                .or_else(|| r["path"].as_str())
                .is_some_and(|q| norm(p).starts_with(norm(Path::new(q))))
                || r["anchors"]
                    .as_array()
                    .is_some_and(|a| a.contains(&json!(s.id)))
        }) {
            return keep(self, "已设为保留");
        }
        if s.attr & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            if fs::read_link(p).is_err() {
                return keep(self, "挂载点或未知链接");
            }
            self.nodes[i].kind = Kind::Link;
            return Ok(());
        }
        if s.attr & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_SYSTEM) != 0 {
            return keep(self, "系统或脱机项");
        }
        if s.attr & FILE_ATTRIBUTE_DIRECTORY == 0 {
            let Ok(info) = scan::standard(&h) else {
                return keep(self, "实占未知");
            };
            self.nodes[i].size = info.AllocationSize.max(0) as u64;
            if info.NumberOfLinks > 1 {
                self.nodes[i].reason = "共享硬链接";
                self.nodes[i].size = 0;
            }
            if project {
                self.nodes[i].reason = "项目文件"
            } else {
                self.nodes[i].kind = Kind::File
            }
            return Ok(());
        }
        let marker = p.join(".git");
        let git = fs::symlink_metadata(&marker);
        let primary = git.as_ref().is_ok_and(|m| m.is_dir());
        let linked = git
            .as_ref()
            .is_ok_and(|m| m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0);
        let generated = matches!(
            n.to_ascii_lowercase().as_str(),
            "node_modules" | "target" | "__pycache__" | ".next" | ".pytest_cache" | ".turbo"
        );
        let project = primary || (project && !generated);
        let k = if linked && !in_tree {
            if let Some(repo) = repository(p) {
                self.repos.insert(i, repo);
                Kind::Checkout
            } else if orphan(p) {
                Kind::Orphan
            } else {
                Kind::Keep
            }
        } else if project || i == 0 || git.is_ok() {
            Kind::Keep
        } else {
            Kind::Folder
        };
        self.nodes[i].kind = k;
        if k == Kind::Keep {
            self.nodes[i].reason = if primary { "主仓库" } else { "项目文件" }
        }
        let Ok(entries) = fs::read_dir(p) else {
            self.nodes[i].kind = Kind::Keep;
            return keep(self, "无权列出内容");
        };
        for entry in entries {
            let Ok(entry) = entry else {
                self.nodes[i].partial = true;
                continue;
            };
            if linked && entry.file_name().eq_ignore_ascii_case(".git") {
                continue;
            }
            let child = self.nodes.len();
            self.visit(
                &entry.path(),
                i,
                project && !linked,
                in_tree || linked,
                live,
            )?;
            self.nodes[i].size += self.nodes[child].size;
            self.nodes[i].partial |= self.nodes[child].partial;
            if self.nodes[child].kind == Kind::Keep
                || matches!(self.nodes[child].kind, Kind::Checkout | Kind::Orphan)
            {
                self.nodes[i].kind = Kind::Keep;
                self.nodes[i].reason = "含保留项或独立工作树";
            }
        }
        if self.nodes[i].partial {
            self.nodes[i].kind = Kind::Keep;
            if self.nodes[i].reason.is_empty() {
                self.nodes[i].reason = "部分未计量"
            }
        }
        if primary && let Ok(list) = git_list(p) {
            for row in list.split("\0\0").skip(1) {
                if field(row, "prunable ").is_some()
                    && let Some(raw) = field(row, "worktree ")
                    && matches!(Path::new(raw).try_exists(), Ok(false))
                {
                    let child = self.push(i, raw.to_owned());
                    self.nodes[child].kind = Kind::Missing;
                    self.repos.insert(child, p.into());
                }
            }
        }
        self.nodes[i].end = self.nodes.len();
        let mut children = std::mem::take(&mut self.nodes[i].children);
        children.sort_by_key(|&j| {
            (
                self.nodes[j].kind != Kind::Missing,
                std::cmp::Reverse(self.nodes[j].size),
            )
        });
        self.nodes[i].children = children;
        Ok(())
    }
    fn roots(&self) -> Vec<usize> {
        let mut out = vec![];
        let mut i = 1;
        while i < self.nodes.len() {
            let n = &self.nodes[i];
            if n.selected {
                out.push(i);
                i = n.end
            } else {
                i += 1
            }
        }
        out
    }
    fn toggle(&mut self, i: usize) -> crate::Result<()> {
        let n = self.nodes.get(i).ok_or("目录失效")?;
        if i == 0 || n.kind == Kind::Keep {
            return Err("已保留".into());
        }
        let yes = !n.selected;
        let end = n.end;
        let mut parent = n.parent;
        while parent != 0 {
            if matches!(self.nodes[parent].kind, Kind::Checkout | Kind::Orphan) {
                return Err("工作树须整体处理".into());
            }
            self.nodes[parent].selected = false;
            parent = self.nodes[parent].parent
        }
        for node in &mut self.nodes[i..end] {
            node.selected = yes
        }
        Ok(())
    }
    pub fn page(
        &mut self,
        at: usize,
        offset: usize,
        toggle: Option<usize>,
    ) -> crate::Result<Value> {
        if let Some(i) = toggle {
            self.toggle(i)?
        }
        let n = self.nodes.get(at).ok_or("目录失效")?;
        let rows=n.children.iter().skip(offset).take(PAGE).map(|&i|{
 let a=&self.nodes[i];
 json!({"id":i,"name":a.name,"bytes":a.size,"kind":a.kind.label(),"reason":a.reason,"partial":a.partial,"selected":a.selected,"some":!a.selected&&self.nodes[i+1..a.end].iter().any(|x|x.selected),"folder":!a.children.is_empty()&&!matches!(a.kind,Kind::Checkout|Kind::Orphan)})
 }).collect::<Vec<_>>();
        let roots = self.roots();
        Ok(
            json!({"at":at,"parent":n.parent,"path":display(&self.path(at)),"offset":offset,"total":n.children.len(),"rows":rows,"count":roots.len(),"bytes":roots.iter().map(|&i|self.nodes[i].size).sum::<u64>()}),
        )
    }
}
fn git_list(p: &Path) -> R<String> {
    git(p, &["worktree", "list", "--porcelain", "-z"])
}
fn repository(p: &Path) -> Option<PathBuf> {
    let admin = pointer(p)?;
    let worktrees = admin.parent()?;
    let common = worktrees.parent()?;
    if name(worktrees) != "worktrees" || name(common) != ".git" {
        return None;
    }
    let repo = checked_dir(common.parent()?).ok()?;
    let _pins = crate::scan::local_directory(&admin).ok()?;
    let back = fs::read_to_string(admin.join("gitdir")).ok()?;
    if norm(Path::new(back.trim())) != norm(&p.join(".git")) {
        return None;
    }
    Some(repo)
}
fn pointer(p: &Path) -> Option<PathBuf> {
    use std::io::Read;
    let mut text = String::new();
    scan::open(&p.join(".git"), false)
        .ok()?
        .take(32768)
        .read_to_string(&mut text)
        .ok()?;
    let path = PathBuf::from(text.trim().strip_prefix("gitdir: ")?);
    (path.is_absolute()&&matches!(path.components().next(),Some(std::path::Component::Prefix(x)) if matches!(x.kind(),std::path::Prefix::Disk(_)))).then_some(path)
}
fn orphan(p: &Path) -> bool {
    pointer(p).is_some_and(|path| {
        path.parent().is_some_and(|d| name(d) == "worktrees")
            && matches!(path.try_exists(), Ok(false))
    })
}
#[test]
fn batch_selection() -> crate::Result<()> {
    let t = tempfile::tempdir()?;
    let root = t.path().join("data");
    fs::create_dir_all(root.join("unknown"))?;
    for f in ["a", "b"] {
        fs::write(root.join("unknown").join(f), "file")?;
    }
    let mut b = Batch::inspect(t.path(), &real(&root)?, &|| true)?;
    b.nodes[1].size = 50_u64 << 30;
    assert_eq!(b.page(0, 0, Some(1))?["bytes"], 50_u64 << 30);
    assert_eq!(b.roots(), [1]);
    b.toggle(2)?;
    assert_eq!(b.roots(), [3]);
    b.toggle(1)?;
    assert_eq!(b.roots(), [1]);
    b.toggle(1)?;
    assert!(b.roots().is_empty());
    Ok(())
}

//! Local disks. Background reports only inspect fixed drives.
use super::*;
use windows_sys::Win32::System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOVABLE};

fn removable(kind: u32, interactive: bool) -> Result<bool> {
    match kind {
        DRIVE_FIXED => Ok(false),
        DRIVE_REMOVABLE if interactive => Ok(true),
        _ => Err("unsupported drive".into()),
    }
}

#[derive(serde::Serialize)]
pub struct Disk {
    pub letter: char,
    pub token: String,
    pub total: u64,
    pub free: u64,
}
fn probe(dir: &Path, letter: char, hash: bool, interactive: bool) -> Result<(Disk, Grant, bool)> {
    if !letter.is_ascii_uppercase() {
        return Err("invalid drive".into());
    }
    let path = [letter as u16, 58, 92, 0];
    let external = removable(unsafe { GetDriveTypeW(path.as_ptr()) }, interactive)?;
    let root = PathBuf::from(format!("{letter}:\\"));
    let grant = Grant::local(&root, &[dir.to_owned()], hash)?;
    let (actual, total, free) = grant.capacity()?;
    if actual != letter || total == 0 || free > total {
        return Err("drive changed".into());
    }
    let token = format!("{:x}", Sha256::digest(grant.scope()?));
    Ok((
        Disk {
            letter,
            token,
            total,
            free,
        },
        grant,
        external,
    ))
}
pub fn list(dir: &Path) -> Vec<Disk> {
    volumes(dir, false).map(|(disk, _)| disk).collect()
}
pub fn choices(dir: &Path) -> Vec<(Disk, bool)> {
    volumes(dir, true).collect()
}
fn volumes(dir: &Path, interactive: bool) -> impl Iterator<Item = (Disk, bool)> + '_ {
    let mask = unsafe { GetLogicalDrives() };
    ('A'..='Z')
        .enumerate()
        .filter(move |(i, _)| mask & (1 << i) != 0)
        .filter_map(move |(_, letter)| {
            probe(dir, letter, false, interactive)
                .ok()
                .map(|(disk, _, external)| (disk, external))
        })
}
pub fn selected(
    dir: &Path,
    selection: &[(char, String)],
    hash: bool,
) -> Result<Vec<([u8; 16], Grant)>> {
    if !(1..=26).contains(&selection.len()) {
        return Err("empty selection".into());
    }
    let mut batch = Vec::new();
    for (letter, token) in selection {
        let (disk, mut grant, _) = probe(dir, *letter, hash, true)?;
        let id: [u8; 16] = grant.scope()?[..16].try_into()?;
        if disk.token != *token || batch.iter().any(|(other, _)| other == &id) {
            return Err("stale or duplicate drive".into());
        }
        grant.drive_choice = Some((*letter, token.clone()));
        batch.push((id, grant))
    }
    Ok(batch)
}
#[test]
fn removable_drives_are_interactive_only() {
    use windows_sys::Win32::System::WindowsProgramming::DRIVE_REMOTE;
    assert!(removable(DRIVE_REMOVABLE, false).is_err());
    assert!(removable(DRIVE_REMOVABLE, true).unwrap());
    assert!(!removable(DRIVE_FIXED, false).unwrap());
    assert!(removable(DRIVE_REMOTE, true).is_err());
}

#[cfg(test)]
#[test]
#[ignore = "Read local disk capacity and verify grants without enumerating files"]
fn drive_selection() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let disks = list(dir);
    let pairs = disks
        .iter()
        .map(|d| (d.letter, d.token.clone()))
        .collect::<Vec<_>>();
    println!(
        "fixed disks {:?}",
        disks.iter().map(|d| d.letter).collect::<Vec<_>>()
    );
    assert!(pairs.iter().any(|d| d.0 == 'C'));
    assert_eq!(selected(dir, &pairs, false)?.len(), pairs.len());
    assert!(selected(dir, &[pairs[0].clone(), pairs[0].clone()], false).is_err());
    assert!(selected(dir, &[('C', "stale".into())], false).is_err());
    assert!(selected(dir, &[('/', "bad".into())], false).is_err());
    Ok(())
}

//! Exact reviewed Windows x64 release profiles. No PATH search, user config,
//! script evaluation, session lookup or runtime learning of trust anchors.
use super::Tool;
use crate::{
    Result,
    scan::{links, open},
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path, PathBuf, Prefix},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::FreeLibrary,
    Security::WinTrust::*,
    Storage::FileSystem::*,
    System::{
        Com::CoTaskMemFree, LibraryLoader::*, SystemServices::IO_REPARSE_TAG_MOUNT_POINT,
        WindowsProgramming::DRIVE_FIXED,
    },
    UI::Shell::*,
};

// Trust anchors are native constants, never supplied by the UI.
const CODEX: &str = "69d0b85808aac67e80670ac1ef90f608957f8fb0460ecbb3c88c16d100c39403";
const DSH_PUBLISHER: &str = "7053603b8526e028fc7a8290fc758413ded1cd24d3cdd7c9673dba9d598c92b8";
const HOST: &str = "d7a480e68dd9577b48ffd57d6bf3989af00d7e9843f523caae09e7f375a5a0c1";
const WRAPPER: &str = "c6c38be7f9f66a7bfb96d5ac9490618f9713df5ffb552cb7e66b831affb20ab9";
const ARCHIVE: &str = "dcba596dba0a2658307a1565ff0bce2b01303d826e6b8fe52d977cff6eda4e96";
const CLI: &str = "dsh/node_modules/@deepseek-ai/dsh-desktop-host/lib/cli.js";
// Additional host files are local release pins, not covered by the ASAR header.
const RUNTIME: &[(&str, &str)] = &[
    (
        "ffmpeg.dll",
        "da8ab9b006e60a56bbbdbe2c23bb62dfe993932055569d58643eead3de855849",
    ),
    (
        "icudtl.dat",
        "e1ed8f674bb8449731b79cae956042da59f9ecbd37c8d3f86586a22b4836e5b2",
    ),
    (
        "snapshot_blob.bin",
        "dee79a25dbebe79a9a4ab7b76b4b2cf53709904d36ae378410d47a2140fcc56b",
    ),
    (
        "v8_context_snapshot.bin",
        "2a1d56d327d286b7ceadb3a48568a2d09322f6960c06ed028429edab911fcd17",
    ),
    (
        "d3dcompiler_47.dll",
        "a05f99734f7c4822fefc12b367af21fd0976ed6608752fb1e1e80b6ece7ecbbb",
    ),
    (
        "dxcompiler.dll",
        "3fc2480d034cf9522eaa49a54aa1be81f6f17bb571065f39cf20c6978d2dae21",
    ),
    (
        "dxil.dll",
        "77e039c905030a641e53658a008b74e90635a5ea9b6b79eabd0f2003bdfca59a",
    ),
    (
        "vk_swiftshader.dll",
        "544b96460edd54f63516cb349c87c01f869a523e1fa8fab74695193d68da4e46",
    ),
    (
        "vulkan-1.dll",
        "8da8b89c08d61d8a17e4c2b0fdc0cb751f0a41b3ddf4ed409f63da80e5d99a53",
    ),
    (
        "resources.pak",
        "38b26096e315f67266720572ab027c880272330e85135141dec6796544bbd7a1",
    ),
    (
        "chrome_100_percent.pak",
        "e423b0dda004e983e54058207a481155d4f692a8d7c60d165294b51304bf716a",
    ),
    (
        "chrome_200_percent.pak",
        "ccb1e730204409aee2e7914f07750488697842c5499b26aa33d81e61185646bd",
    ),
    (
        "vk_swiftshader_icd.json",
        "32d83ff113fef532a9f97e0d2831f8656628ab1c99e9060f0332b1532839afd9",
    ),
];
// These final vendor-signed files differ from the build-time directory.
// Updated versions of these modules require the pinned DeepSeek publisher.
const NATIVE: &[(&str, u64, &str)] = &[
    (
        r"lib\native\win32-x64\frame-forwarding.node",
        222704,
        "38a2f41dcfa1820cf523a33b71ac8c34d32671a79fe26ca08c93d42ed8385a94",
    ),
    (
        r"lib\native\win32-x64\shared-texture-hop.node",
        51184,
        "6178c6af05124f4313aa6f018ae12567ede0f5acdf95f7d5bfedcb977e26e400",
    ),
    (
        r"lib\native\win32-x64\shared-texture-ingress.node",
        63984,
        "ae9e9b8ceae1555fa90fb33236230111fa51e091b636a8846d2d59223eeffad7",
    ),
];

const AGY: &str = "a96005a611213c9136a0d54c3b842076c2ee93ee7fd40455e24bd84da1203018";
const GROK: &str = "a9dbc7d1083fac53dae9d4d9f3601b1622290fb2b86ef4468add647ac8bdf1d3";
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}
pub(crate) fn profile() -> Result<PathBuf> {
    let mut raw = null_mut();
    unsafe {
        if SHGetKnownFolderPath(&FOLDERID_Profile, 0, null_mut(), &mut raw) != 0 || raw.is_null() {
            return Err("profile unavailable".into());
        }
        let mut len = 0;
        while *raw.add(len) != 0 {
            len += 1
        }
        let path = PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(
            raw, len,
        )));
        CoTaskMemFree(raw.cast());
        Ok(path)
    }
}
pub(crate) fn signed(path: &Path, file: &File) -> Result<()> {
    verify_signature(path, file, None)
}

// Inspect the primary publisher while the verified WinTrust state is live.
// The SHA-1 thumbprint is the certificate identifier in the MSI inventory.
// File integrity is checked independently with SHA-256.
fn publisher_matches(data: &WINTRUST_DATA, expected: &str) -> bool {
    use windows_sys::Win32::Security::Cryptography::{
        CERT_SHA1_HASH_PROP_ID, CertGetCertificateContextProperty,
    };
    if data.hWVTStateData.is_null() || expected.len() != 40 {
        return false;
    }
    let mut digest = [0u8; 20];
    let mut size = digest.len() as u32;
    unsafe {
        let provider = WTHelperProvDataFromStateData(data.hWVTStateData);
        if provider.is_null() {
            return false;
        }
        let Some(signer) = WTHelperGetProvSignerFromChain(provider, 0, 0, 0).as_ref() else {
            return false;
        };
        if signer.csCertChain == 0 || signer.pasCertChain.is_null() {
            return false;
        }
        let cert = (*signer.pasCertChain).pCert;
        if cert.is_null()
            || CertGetCertificateContextProperty(
                cert,
                CERT_SHA1_HASH_PROP_ID,
                digest.as_mut_ptr().cast(),
                &mut size,
            ) == 0
            || size != 20
        {
            return false;
        }
    }
    digest
        .iter()
        .zip(expected.as_bytes().as_chunks::<2>().0)
        .all(|(byte, pair)| {
            std::str::from_utf8(pair)
                .ok()
                .and_then(|s| u8::from_str_radix(s, 16).ok())
                == Some(*byte)
        })
}
// Inspect the primary publisher from the same trust-provider state that
// validated the file. A timestamp countersigner cannot supply this pin.
fn publisher(state: windows_sys::Win32::Foundation::HANDLE) -> Option<[u8; 32]> {
    if state.is_null() {
        return None;
    }
    // SAFETY: provider-owned pointers remain live until WTD_STATEACTION_CLOSE.
    unsafe {
        let provider = WTHelperProvDataFromStateData(state);
        if provider.is_null() {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(provider, 0, 0, 0);
        if signer.is_null() {
            return None;
        }
        let cert = WTHelperGetProvCertFromChain(signer, 0)
            .as_ref()?
            .pCert
            .as_ref()?;
        if cert.pbCertEncoded.is_null() || !(1..=1048576).contains(&cert.cbCertEncoded) {
            return None;
        }
        let bytes = std::slice::from_raw_parts(cert.pbCertEncoded, cert.cbCertEncoded as usize);
        Some(Sha256::digest(bytes).into())
    }
}

/// Keep the executable and its local parent chain pinned while enabling login.
pub fn signed_desktop(certificate: [u8; 32]) -> Result<Vec<File>> {
    login_image(Some(certificate))
}
pub fn login_image(certificate: Option<[u8; 32]>) -> Result<Vec<File>> {
    let path = std::env::current_exe()?;
    let mut pins = crate::scan::local_directory(path.parent().ok_or("missing directory")?)?;
    let file = open(&path, false)?;
    if links(&file)? != 1 || certificate == Some([0; 32]) {
        return Err("unsupported desktop".into());
    }
    if let Some(cert) = certificate {
        verify_pinned_signature(&path, &file, Some(cert))?;
    }
    pins.push(file);
    Ok(pins)
}

pub fn signed_worker(path: &Path, image: [u8; 32], certificate: [u8; 32]) -> Result<crate::Image> {
    let _parents = crate::scan::local_directory(path.parent().ok_or("missing directory")?)?;
    let mut file = open(path, false)?;
    if links(&file)? != 1 || file.metadata()?.len() > 64 * 1024 * 1024 || certificate == [0; 32] {
        return Err("unsupported worker".into());
    }
    let mut h = Sha256::new();
    io::copy(&mut file, &mut h)?;
    if h.finalize()[..] != image {
        return Err("worker build mismatch".into());
    }
    file.rewind()?;
    verify_pinned_signature(path, &file, Some(certificate))?;
    // The launcher rehashes the final locked copy against the same build pin.
    Ok(crate::Image {
        path: path.to_owned(),
        digest: image,
    })
}

pub(crate) fn verify_pinned_signature(
    path: &Path,
    file: &File,
    expected: Option<[u8; 32]>,
) -> Result<()> {
    verify_publisher(path, file, |data| {
        expected.is_none_or(|pin| publisher(data.hWVTStateData) == Some(pin))
    })
}
pub(crate) fn verify_signature(path: &Path, file: &File, expected: Option<&str>) -> Result<()> {
    verify_publisher(path, file, |data| {
        expected.is_none_or(|pin| publisher_matches(data, pin))
    })
}
fn verify_publisher(
    path: &Path,
    file: &File,
    check: impl FnOnce(&WINTRUST_DATA) -> bool,
) -> Result<()> {
    let name = wide(path);
    let mut item = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: name.as_ptr(),
        hFile: file.as_raw_handle(),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut item },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let rc = unsafe {
        WinVerifyTrust(
            null_mut(),
            &mut action,
            std::ptr::from_mut(&mut data).cast(),
        )
    };
    let matched = rc == 0 && check(&data);
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe {
        WinVerifyTrust(
            null_mut(),
            &mut action,
            std::ptr::from_mut(&mut data).cast(),
        )
    };
    if rc != 0 {
        return Err(format!("Authenticode rejected {rc:#x}").into());
    }
    if !matched {
        return Err("unexpected publisher".into());
    }
    Ok(())
}
fn header_anchor(path: &Path) -> Result<String> {
    struct Module(*mut std::ffi::c_void);
    impl Drop for Module {
        fn drop(&mut self) {
            unsafe {
                FreeLibrary(self.0);
            }
        }
    }
    let bytes = unsafe {
        let h = LoadLibraryExW(
            wide(path).as_ptr(),
            null_mut(),
            LOAD_LIBRARY_AS_IMAGE_RESOURCE | LOAD_LIBRARY_AS_DATAFILE,
        );
        if h.is_null() {
            return Err("missing host resource".into());
        }
        let _hold = Module(h);
        let r = FindResourceW(
            h,
            windows_sys::w!("ElectronAsar"),
            windows_sys::w!("Integrity"),
        );
        if r.is_null() {
            return Err("missing ASAR binding".into());
        }
        let size = SizeofResource(h, r) as usize;
        let loaded = LoadResource(h, r);
        if loaded.is_null() || !(1..=65536).contains(&size) {
            return Err("invalid resource".into());
        }
        let src = LockResource(loaded);
        if src.is_null() {
            return Err("invalid binding".into());
        }
        std::slice::from_raw_parts(src.cast::<u8>(), size).to_vec()
    };
    #[derive(serde::Deserialize)]
    struct Binding {
        file: String,
        alg: String,
        value: String,
    }
    let entries: Vec<Binding> = serde_json::from_slice(&bytes)?;
    let mut matches = entries
        .into_iter()
        .filter(|v| v.file == r"resources\app.asar");
    let e = matches.next().ok_or("archive unbound")?;
    if matches.next().is_some() || e.alg != "SHA256" {
        return Err("ambiguous binding".into());
    }
    Ok(e.value)
}

#[derive(Default)]
pub(super) struct Pins {
    dirs: BTreeMap<PathBuf, File>,
    files: Vec<File>,
    origins: Vec<(PathBuf, String)>,
    redirects: Vec<(PathBuf, PathBuf, File)>,
}
fn attrs(path: &Path) -> io::Result<File> {
    File::options()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}
fn target(path: &Path) -> Result<PathBuf> {
    let t = fs::read_link(path)?;
    if let Some(s) = t.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        return Ok(PathBuf::from(s));
    }
    Ok(t)
}
#[derive(Debug)]
pub(super) struct DigestMismatch(&'static str, usize);

impl std::fmt::Display for DigestMismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} release digest mismatch at index {}", self.0, self.1)
    }
}
impl std::error::Error for DigestMismatch {}

impl Pins {
    pub(super) fn dir(&mut self, p: &Path) -> Result<()> {
        if self.dirs.contains_key(p) {
            return Ok(());
        }
        if let Some(parent) = p.parent() {
            self.dir(parent)?
        } else {
            let Some(Component::Prefix(prefix)) = p.components().next() else {
                return Err("no drive".into());
            };
            if !matches!(prefix.kind(), Prefix::Disk(_))
                || !p.is_absolute()
                || unsafe { GetDriveTypeW(wide(p).as_ptr()) } != DRIVE_FIXED
            {
                return Err("fixed local disk required".into());
            }
        }
        let pin = attrs(p)?;
        let m = pin.metadata()?;
        if !m.is_dir()
            || m.file_attributes()
                & (FILE_ATTRIBUTE_REPARSE_POINT
                    | FILE_ATTRIBUTE_OFFLINE
                    | FILE_ATTRIBUTE_RECALL_ON_OPEN
                    | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
                != 0
        {
            return Err("unreviewed directory".into());
        }
        self.dirs.insert(p.to_path_buf(), pin);
        Ok(())
    }
    fn junction(&mut self, path: &Path, expected: PathBuf) -> Result<()> {
        self.dir(path.parent().ok_or("junction parent")?)?;
        let pin = attrs(path)?;
        let mut tag = FILE_ATTRIBUTE_TAG_INFO::default();
        if unsafe {
            GetFileInformationByHandleEx(
                pin.as_raw_handle(),
                FileAttributeTagInfo,
                std::ptr::from_mut(&mut tag).cast(),
                std::mem::size_of_val(&tag) as u32,
            )
        } == 0
            || tag.ReparseTag != IO_REPARSE_TAG_MOUNT_POINT
            || target(path)? != expected
        {
            return Err("unreviewed junction".into());
        }
        self.redirects.push((path.to_owned(), expected, pin));
        Ok(())
    }
    // Signed standalone releases can change contents without changing publisher.
    // Keep the verified image open and record its actual digest for every receipt.
    fn standalone(&mut self, path: &Path, baseline: &str, publisher: &str) -> Result<()> {
        self.dir(path.parent().ok_or("file parent")?)?;
        let mut f = open(path, false)?;
        if links(&f)? != 1 {
            return Err("shared executable".into());
        }
        let mut hash = Sha256::new();
        io::copy(&mut f, &mut hash)?;
        let digest = format!("{:x}", hash.finalize());
        f.rewind()?;
        if digest == baseline {
            signed(path, &f)?;
        } else {
            verify_pinned_signature(path, &f, Some(digest_bytes(publisher)))?;
        }
        self.files.push(f);
        self.origins.push((path.to_owned(), digest));
        Ok(())
    }
    pub(super) fn file(&mut self, path: &Path, digest: &str) -> Result<File> {
        self.dir(path.parent().ok_or("file parent")?)?;
        let mut f = open(path, false)?;
        if links(&f)? != 1 {
            return Err("shared executable".into());
        }
        let mut hash = Sha256::new();
        io::copy(&mut f, &mut hash)?;
        if !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(digest) {
            let component = match digest {
                CODEX => "codex",
                HOST => "host",
                WRAPPER => "wrapper",
                ARCHIVE => "archive",
                _ => "external",
            };
            return Err(DigestMismatch(component, self.files.len()).into());
        }
        f.rewind()?;
        self.files.push(f.try_clone()?);
        self.origins.push((path.to_owned(), digest.to_owned()));
        Ok(f)
    }
}
/// Keeps paths pinned through the caller's suspended launch and final check.
/// This attests to installation identity only, never login or execution policy.
pub struct Package {
    pins: Pins,
    tool: Tool,
    image: PathBuf,
    entry: Option<PathBuf>,
}
fn digest_bytes(hex: &str) -> [u8; 32] {
    std::array::from_fn(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
}
fn codex_release(base: &Path, release: &Path) -> bool {
    release.parent() == Some(base.join("releases").as_path())
        && release
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix("-x86_64-pc-windows-msvc"))
            .is_some_and(|v| {
                v.starts_with(|c: char| c.is_ascii_digit())
                    && v.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".-+".contains(&c))
            })
}
impl Package {
    pub(super) fn stage(&self, dir: &Path, live: impl Fn() -> bool) -> Result<Self> {
        if self.tool != Tool::Dsh {
            return Err("unexpected tool".into());
        }
        let root = self.image.parent().ok_or("installation")?;
        let mut pins = Pins::default();
        pins.dir(dir)?;
        for ((path, digest), mut source) in self.pins.origins.iter().zip(&self.pins.files) {
            if !live() {
                return Err("withdrawn during staging".into());
            }
            if digest == WRAPPER {
                continue;
            }
            let dest = dir.join(path.strip_prefix(root)?);
            let parent = dest.parent().ok_or("file parent")?;
            fs::create_dir_all(parent)?;
            pins.dir(parent)?;
            source.rewind()?;
            io::copy(&mut source, &mut File::create_new(&dest)?)?;
            let copied = pins.file(&dest, digest)?;
            if path == &self.image {
                signed(&dest, &copied)?
            }
        }
        if pins.files.len() + 1 != self.pinned_files() {
            return Err("incomplete staging".into());
        }
        Ok(Self {
            pins,
            tool: self.tool,
            image: dir.join(self.image.strip_prefix(root)?),
            entry: Some(dir.join(self.script().ok_or("entry")?.strip_prefix(root)?)),
        })
    }
    pub fn verify(tool: Tool) -> Result<Self> {
        let home = profile()?;
        let programs = home.join(r"AppData\Local\Programs");
        let mut pins = Pins::default();
        let (image, entry) = match tool {
            Tool::Codex => {
                let base = home.join(r".codex\packages\standalone");
                let release = target(&base.join("current"))?;
                if !codex_release(&base, &release) {
                    return Err("unexpected Codex release path".into());
                }
                pins.junction(
                    &programs.join(r"OpenAI\Codex\bin"),
                    base.join(r"current\bin"),
                )?;
                pins.junction(&base.join("current"), release.clone())?;
                let exe = release.join(r"bin\codex.exe");
                pins.standalone(
                    &exe,
                    CODEX,
                    "87cd17ecd3016604e7d12360c4dc39240097aff9cdf2d623b8efb9d2e737864b",
                )?;
                (exe, None)
            }
            Tool::Dsh => {
                let root = programs.join("DeepSeek Harness");
                pins.file(&root.join(r"resources\runtime\cli\bin\dsh.cmd"), WRAPPER)?;
                let exe = root.join("DeepSeek Harness.exe");
                pins.standalone(&exe, HOST, DSH_PUBLISHER)?;
                let legacy = pins.origins.last().is_some_and(|(_, h)| h == HOST);
                let anchor = header_anchor(&exe)?;
                let path = root.join(r"resources\app.asar");
                // Pin the open archive while verifying every entry against the
                // manifest authenticated by the signed Electron host.
                pins.dir(path.parent().ok_or("archive path")?)?;
                let mut ar = open(&path, false)?;
                if links(&ar)? != 1 {
                    return Err("shared archive".into());
                }
                let mut digest = Sha256::new();
                io::copy(&mut ar, &mut digest)?;
                let actual = format!("{:x}", digest.finalize());
                if legacy && actual != ARCHIVE {
                    return Err("archive changed".into());
                }
                ar.rewind()?;
                pins.origins.push((path.clone(), actual));
                pins.files.push(ar.try_clone()?);
                for (file, digest) in RUNTIME {
                    let file = root.join(file);
                    if !legacy && file.extension().is_some_and(|v| v == "dll") {
                        match pins.file(&file, digest) {
                            Ok(_) => {}
                            Err(e) if e.is::<DigestMismatch>() => {
                                pins.standalone(&file, digest, DSH_PUBLISHER)?
                            }
                            Err(e) => return Err(e),
                        }
                    } else {
                        pins.file(&file, digest)?;
                    }
                }
                archive(
                    &mut ar,
                    &anchor,
                    &root.join(r"resources\app.asar.unpacked"),
                    &mut pins,
                )?;
                (exe, Some(path.join(CLI.replace('/', r"\"))))
            }
            Tool::Agy => {
                let exe = home.join(r"AppData\Local\agy\bin\agy.exe");
                pins.standalone(
                    &exe,
                    AGY,
                    "2029505d14baf18af60a0d1a7d8b56447db643b32faa849d4c08d2ab1ff3a4fd",
                )?;
                (exe, None)
            }
            Tool::Grok => {
                let exe = home.join(r".grok\bin\grok.exe");
                pins.standalone(
                    &exe,
                    GROK,
                    "148ae8d5c2af4772eb2b6909d51ab2bc24cb55f439982a740e5b254cdf99b82c",
                )?;
                (exe, None)
            }
            _ => return Err("no reviewed profile".into()),
        };
        let package = Self {
            pins,
            tool,
            image,
            entry,
        };
        package.recheck()?;
        Ok(package)
    }
    pub fn recheck(&self) -> Result<()> {
        for (link, expected, _) in &self.pins.redirects {
            if target(link)? != *expected {
                return Err("redirect changed".into());
            }
        }
        Ok(())
    }
    pub fn tool(&self) -> Tool {
        self.tool
    }
    pub fn hash(&self) -> [u8; 32] {
        let (_, digest) = self
            .pins
            .origins
            .iter()
            .find(|(path, _)| path == &self.image)
            .expect("verified image");
        digest_bytes(digest)
    }
    pub fn baseline(&self) -> bool {
        let digest = match self.tool {
            Tool::Codex => CODEX,
            Tool::Grok => GROK,
            Tool::Agy => AGY,
            Tool::Dsh => HOST,
            _ => return false,
        };
        self.hash() == digest_bytes(digest)
    }
    pub fn executable(&self) -> &Path {
        &self.image
    }
    pub fn script(&self) -> Option<&Path> {
        self.entry.as_deref()
    }
    pub fn pinned_files(&self) -> usize {
        self.pins.files.len()
    }
}

fn archive(ar: &mut File, anchor: &str, external: &Path, pins: &mut Pins) -> Result<()> {
    use serde_json::Value;
    let mut buf = [0; 16];
    ar.read_exact(&mut buf)?;
    let word = |i: usize| u32::from_le_bytes(buf[i..i + 4].try_into().unwrap()) as usize;
    let len = word(12);
    if word(0) != 4 || word(4) > 32 * 1024 * 1024 || word(4) != word(8) + 4 || len + 8 > word(4) {
        return Err("invalid header size".into());
    }
    let mut data = vec![0; len];
    ar.read_exact(&mut data)?;
    if format!("{:x}", Sha256::digest(&data)) != anchor {
        return Err("signed header mismatch".into());
    }
    let tree: Value = serde_json::from_slice(&data)?;
    let legacy = pins.origins.iter().any(|(_, h)| h == HOST);
    let mut todo = vec![(PathBuf::new(), &tree)];
    let mut cli = false;
    while let Some((parent, node)) = todo.pop() {
        for (name, item) in node["files"].as_object().ok_or("missing entries")? {
            if name.contains([':', '/', '\\', '\0'])
                || name.ends_with(['.', ' '])
                || name.is_empty()
                || item.get("link").is_some()
            {
                return Err("unsafe archive entry".into());
            }
            let rel = parent.join(name);
            if item.get("files").is_some() {
                todo.push((rel, item));
                continue;
            }
            let hash = item["integrity"]["hash"]
                .as_str()
                .ok_or("missing integrity")?;
            if item["integrity"]["algorithm"] != "SHA256" {
                return Err("unknown integrity".into());
            }
            let size = item["size"].as_u64().ok_or("size")?;
            if item["unpacked"] == true {
                let path = external.join(&rel);
                if let Some((_, len, digest)) =
                    NATIVE.iter().find(|(name, _, _)| Path::new(name) == rel)
                {
                    if legacy {
                        let f = pins.file(&path, digest)?;
                        if f.metadata()?.len() != *len {
                            return Err("native module size".into());
                        }
                        signed(&path, &f)?;
                    } else {
                        pins.standalone(&path, digest, DSH_PUBLISHER)?;
                    }
                } else if pins.file(&path, hash)?.metadata()?.len() != size {
                    return Err("external size".into());
                }
            } else if !legacy || rel == Path::new(CLI) {
                let offset = item["offset"].as_str().ok_or("offset")?.parse::<u64>()?;
                ar.seek(SeekFrom::Start(
                    (8 + word(4) as u64).checked_add(offset).ok_or("overflow")?,
                ))?;
                let mut h = Sha256::new();
                if io::copy(&mut ar.take(size), &mut h)? != size
                    || format!("{:x}", h.finalize()) != hash
                {
                    return Err("entry mismatch".into());
                }
                cli |= rel == Path::new(CLI);
            }
        }
    }
    if !cli {
        return Err("missing entry".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worker_pin_alone_cannot_authorize_an_unsigned_file() -> Result<()> {
        let d = tempfile::tempdir()?;
        let exe = d.path().join("WuMode-File-Worker.exe");
        let bytes = b"not a signed worker";
        let pin = Sha256::digest(bytes).into();
        fs::write(&exe, bytes)?;
        assert!(signed_worker(&exe, pin, [0; 32]).is_err());
        assert!(
            signed_worker(&exe, [1; 32], [2; 32])
                .err()
                .unwrap()
                .to_string()
                .contains("build mismatch")
        );
        assert!(
            signed_worker(&exe, pin, [2; 32])
                .err()
                .unwrap()
                .to_string()
                .contains("Authenticode rejected")
        );
        fs::hard_link(&exe, d.path().join("alias"))?;
        assert!(
            signed_worker(&exe, pin, [2; 32])
                .err()
                .unwrap()
                .to_string()
                .contains("unsupported worker")
        );
        Ok(())
    }
    #[test]
    fn no_generic_redirect_or_wrapper_exception() -> Result<()> {
        let d = tempfile::Builder::new().prefix("独立 工具 ").tempdir()?;
        let link = d.path().join("bin");
        let actual = d.path().join("version");
        fs::create_dir(&actual)?;
        crate::file_checks::junction(&link, &actual)?;
        let mut p = Pins::default();
        assert!(p.dir(&link).is_err());
        assert!(p.junction(&link, d.path().join("other")).is_err());
        assert!(p.junction(&actual, actual.clone()).is_err());
        p.junction(&link, actual.clone())?;
        let exe = actual.join("dsh.cmd");
        fs::write(&exe, b"changed")?;
        assert!(p.file(&exe, WRAPPER).is_err());
        let hash = format!("{:x}", Sha256::digest(b"changed"));
        let mut pinned = p.file(&exe, &hash)?;
        assert!(fs::write(&exe, b"replaced").is_err());
        assert!(signed(&exe, &pinned).is_err());
        assert!(archive(&mut pinned, &hash, &actual, &mut p).is_err());
        Ok(())
    }
}

#[test]
fn accepts_version_changes_only_inside_the_codex_release_tree() {
    let root = Path::new("standalone");
    let file = "3.1.0-beta.4-x86_64-pc-windows-msvc";
    assert!(codex_release(root, &root.join("releases").join(file)));
    assert!(!codex_release(root, &root.join("other").join(file)));
    assert!(!codex_release(root, &root.join("releases").join("random")));
}

#[test]
fn local_component_hex_case_does_not_change_trust() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("client.exe");
    fs::write(&path, b"sample")?;
    let upper = format!("{:X}", Sha256::digest(b"sample"));
    let mut pins = Pins::default();
    pins.file(&path, &upper)?;
    assert!(pins.file(&path, &"A".repeat(64)).is_err());
    Ok(())
}

#[test]
#[ignore = "reads installed agent packages and runs only version/help commands"]
fn installed_connection_probes() {
    for tool in [Tool::Codex, Tool::Dsh, Tool::Agy, Tool::Grok] {
        let p = Package::verify(tool).unwrap_or_else(|e| panic!("{tool:?} installation: {e}"));
        let c = super::harness::inspect(&p).unwrap_or_else(|e| panic!("{tool:?} inspection: {e}"));
        eprintln!(
            "{tool:?} version {}, json {}, permissions {}, policy {}, diagnostics {}",
            c.version, c.json, c.permission_flag, c.policy_flag, c.diagnostic_bytes
        );
        assert!(
            c.json && c.permission_flag && c.policy_flag && c.diagnostic_bytes == 0,
            "{tool:?}"
        );
    }
}

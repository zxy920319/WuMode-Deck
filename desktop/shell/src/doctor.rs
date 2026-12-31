//! Intercept retired entry points before instance activation. Never forward payloads.
use sha2::{Digest, Sha256};
use std::io::Write;
use std::os::windows::io::AsRawHandle;

fn doctor() -> (i32, String) {
    let web = tauri::webview_version().is_ok_and(|v| !v.trim().is_empty());
    let worker = super::worker_image().is_ok_and(|image| {
        let Ok(file) = std::fs::File::open(image.path) else {
            return false;
        };
        let mut hash = Sha256::new();
        let mut limited = std::io::Read::take(file, 128 * 1024 * 1024 + 1);
        std::io::copy(&mut limited, &mut hash).is_ok_and(|n| n <= 128 * 1024 * 1024)
            && <[u8; 32]>::from(hash.finalize()) == image.digest
    });
    let client = wumode_core::tools::proposal::check_client().is_ok();
    let signed = super::WORKER_CERT.is_some();
    (
        if web && worker { 0 } else { 3 },
        format!(
            "WuMode · WebView2={web} Worker={worker} signedPolicy={signed} Client={client}。Client 未通过时不能受托执行，本机盘点不依赖 Client。请在执行与权限中单独核对工具与设备。"
        ),
    )
}
pub fn route() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    let head = args.next()?.to_str()?.to_ascii_lowercase();
    if head != "doctor" {
        return None;
    }
    let note = if args.len() == 0 {
        doctor()
    } else {
        (2, "自检不接受额外参数。".to_owned())
    };
    let mut output = std::io::stdout();
    let handle = output.as_raw_handle();
    if handle.is_null() || handle as isize == -1 {
        rfd::MessageDialog::new()
            .set_title("WuMode")
            .set_description(crate::language::text(&note.1))
            .show();
    } else {
        let _ = writeln!(output, "{}", note.1);
        let _ = output.flush();
    }
    Some(note.0)
}

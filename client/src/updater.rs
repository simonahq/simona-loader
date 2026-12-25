use crate::api::{self, Wake};
use loader_api::{ClientUpdateInfo, obf::hex_encode, semver_gt};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
};

#[derive(Clone, Debug)]
pub enum UpdateEvent {
    Checking,
    UpToDate,
    Downloading {
        version: String,
        downloaded: u64,
        total: u64,
    },
    Verifying {
        version: String,
    },
    Restarting {
        version: String,
    },
    Failed(String),
}

struct HashingWriter<W: Write> {
    inner: W,
    hasher: Sha256,
}

impl<W: Write> HashingWriter<W> {
    fn new(inner: W) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
        }
    }

    fn finish(mut self) -> std::io::Result<String> {
        self.inner.flush()?;
        Ok(hex_encode(&self.hasher.finalize()))
    }
}

impl<W: Write> Write for HashingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hasher.update(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex_encode(&hasher.finalize()))
}

/// Returns `true` when the currently running binary already has the exact SHA-256
/// advertised by `info`, preventing an infinite self-update loop when the server's
/// release version label is newer than the binary's compiled `CARGO_PKG_VERSION`.
pub fn is_same_binary(exe: &Path, expected_sha256: &str) -> bool {
    sha256_file(exe)
        .map(|actual| actual.eq_ignore_ascii_case(expected_sha256))
        .unwrap_or(false)
}

pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let old = old_backup_path(&exe);
        let _ = fs::remove_file(old);
        let tmp = temp_update_path(&exe);
        let _ = fs::remove_file(tmp);
    }
}

fn temp_update_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(".update.tmp");
    exe.with_file_name(name)
}

fn old_backup_path(exe: &Path) -> PathBuf {
    let mut name = exe.file_name().unwrap_or_default().to_os_string();
    name.push(".old");
    exe.with_file_name(name)
}

pub fn swap_binary(exe: &Path, tmp: &Path) -> Result<(), &'static str> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(tmp, fs::Permissions::from_mode(0o755))
            .map_err(|_| "Could not set executable permissions")?;
        fs::rename(tmp, exe).map_err(|_| "Could not replace executable")?;
        Ok(())
    }

    #[cfg(windows)]
    {
        let old = old_backup_path(exe);
        let _ = fs::remove_file(&old);
        fs::rename(exe, &old).map_err(|_| "Could not stage current executable")?;
        if let Err(_) = fs::rename(tmp, exe) {
            let _ = fs::rename(&old, exe);
            return Err("Could not install update; rolled back");
        }
        Ok(())
    }
}

pub const MAX_UPDATE_BYTES: u64 = 64 * 1024 * 1024;

pub fn validate_update_url(url_path: &str) -> bool {
    url_path.starts_with("/update/")
        && !url_path.contains("..")
        && !url_path.contains('\\')
        && !url_path.contains("//")
        && !url_path.contains('@')
        && !url_path.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn create_private_temp(path: &Path) -> std::io::Result<File> {
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
}

fn apply_update(
    info: &ClientUpdateInfo,
    tx: &mpsc::Sender<UpdateEvent>,
    wake: &Wake,
) -> Result<(), String> {
    if !validate_update_url(&info.url) {
        return Err("Invalid update URL".to_owned());
    }
    if info.size == 0 || info.size > MAX_UPDATE_BYTES {
        return Err("Update size out of allowed bounds".to_owned());
    }

    let exe =
        std::env::current_exe().map_err(|_| "Could not locate current executable".to_owned())?;
    if is_same_binary(&exe, &info.sha256) {
        return Ok(());
    }
    let tmp = temp_update_path(&exe);
    let _ = fs::remove_file(&tmp);

    let file = create_private_temp(&tmp)
        .map_err(|_| "Could not create temp update file".to_owned())?;
    let mut writer = HashingWriter::new(file);

    let version = info.version.clone();
    let mut last_pct = 101u64;
    let dl_result = api::client().download_stream(&info.url, info.size, &mut writer, |downloaded, total| {
        let pct = downloaded.saturating_mul(100).checked_div(total).unwrap_or(0);
        if pct != last_pct || downloaded == total {
            last_pct = pct;
            let _ = tx.send(UpdateEvent::Downloading {
                version: version.clone(),
                downloaded,
                total,
            });
            wake();
        }
    });

    if let Err(err) = dl_result {
        drop(writer);
        let _ = fs::remove_file(&tmp);
        return Err(err.message().to_owned());
    }

    let _ = tx.send(UpdateEvent::Verifying {
        version: version.clone(),
    });
    wake();

    let actual_sha = writer
        .finish()
        .map_err(|_| "Failed writing update file".to_owned())?;
    if !actual_sha.eq_ignore_ascii_case(&info.sha256) {
        let _ = fs::remove_file(&tmp);
        return Err("Update checksum mismatch; aborted".to_owned());
    }

    if let Err(err) = swap_binary(&exe, &tmp) {
        let _ = fs::remove_file(&tmp);
        return Err(err.to_owned());
    }

    let _ = tx.send(UpdateEvent::Restarting { version });
    wake();

    let args: Vec<_> = std::env::args_os().skip(1).collect();
    Command::new(&exe)
        .args(args)
        .spawn()
        .map_err(|_| "Update installed, please restart manually".to_owned())?;
    std::process::exit(0);
}

pub fn spawn_check_and_update(wake: Wake) -> mpsc::Receiver<UpdateEvent> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(UpdateEvent::Checking);
        wake();
        let current = env!("CARGO_PKG_VERSION");
        match api::client().check_update(api::PLATFORM) {
            Ok(resp) => {
                if let Some(info) =
                    resp.update
                        .filter(|u| resp.available && semver_gt(&u.version, current))
                {
                    if std::env::current_exe()
                        .ok()
                        .is_some_and(|exe| is_same_binary(&exe, &info.sha256))
                    {
                        let _ = tx.send(UpdateEvent::UpToDate);
                        wake();
                    } else if let Err(msg) = apply_update(&info, &tx, &wake) {
                        let _ = tx.send(UpdateEvent::Failed(msg));
                        wake();
                    } else {
                        let _ = tx.send(UpdateEvent::UpToDate);
                        wake();
                    }
                } else {
                    let _ = tx.send(UpdateEvent::UpToDate);
                    wake();
                }
            }
            Err(_) => {
                let _ = tx.send(UpdateEvent::UpToDate);
                wake();
            }
        }
    });
    rx
}

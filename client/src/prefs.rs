use serde::{Deserialize, Serialize};
use simona_ui::style::colors::DEFAULT_ACCENT_RGB;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

const MAX_PREFS_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub accent_rgb: u32,
    pub compact: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            accent_rgb: DEFAULT_ACCENT_RGB,
            compact: false,
        }
    }
}

impl Prefs {
    pub fn sanitized(mut self) -> Self {
        self.accent_rgb &= 0x00FF_FFFF;
        self
    }
}

fn prefs_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .filter(|v| !v.is_empty())
            .map(|base| PathBuf::from(base).join("simona-loader"))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|h| PathBuf::from(h).join(".config"))
            })
            .map(|base| base.join("simona-loader"))
    }
}

pub fn prefs_path() -> Option<PathBuf> {
    prefs_dir().map(|dir| dir.join("prefs.json"))
}

pub fn load_from(path: &Path) -> Prefs {
    let Ok(meta) = fs::metadata(path) else {
        return Prefs::default();
    };
    if !meta.is_file() || meta.len() as usize > MAX_PREFS_BYTES {
        return Prefs::default();
    }
    let Ok(bytes) = fs::read(path) else {
        return Prefs::default();
    };
    serde_json::from_slice::<Prefs>(&bytes)
        .map(Prefs::sanitized)
        .unwrap_or_default()
}

pub fn save_to(path: &Path, prefs: &Prefs) -> std::io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("invalid prefs path"))?;
    fs::create_dir_all(parent)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    let payload =
        serde_json::to_vec_pretty(&prefs.sanitized()).map_err(std::io::Error::other)?;

    static NEXT_TMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let mut tmp_file = None;
    let mut tmp_path = PathBuf::new();
    for _ in 0..16 {
        let id = NEXT_TMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let candidate = parent.join(format!(".prefs-{}-{id}.tmp", std::process::id()));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&candidate) {
            Ok(f) => {
                tmp_path = candidate;
                tmp_file = Some(f);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    let mut file = tmp_file.ok_or_else(|| std::io::Error::other("cannot create temp prefs"))?;
    if let Err(err) = file.write_all(&payload).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    drop(file);
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

pub fn load() -> Prefs {
    prefs_path().map(|p| load_from(&p)).unwrap_or_default()
}

pub fn save(prefs: &Prefs) -> std::io::Result<()> {
    let Some(path) = prefs_path() else {
        return Ok(());
    };
    save_to(&path, prefs)
}

use loader_api::{
    AuthRequest, CatalogResponse, ClientRoute, LogoutRequest, RememberLoginRequest, RunRequest,
    ScriptsRequest,
    client::{ApiClient, ApiError},
    obf::{self, hex_encode},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
};

#[derive(Clone, Default)]
pub struct CatalogItem {
    pub title: String,
    pub available: bool,
    pub has_scripts: bool,
}

#[derive(Clone, Default)]
pub struct Session {
    pub token: String,
    pub role: String,
    pub nick: String,
    pub portal_path: Option<String>,
    pub rotated_remember: Option<String>,
    pub items: BTreeMap<String, CatalogItem>,
}

pub fn portal_full_url(portal_path: &str) -> Option<String> {
    if !portal_path.starts_with("/u/") {
        return None;
    }
    let origin = loader_api::EndpointConfig::resolve().origin().to_owned();
    Some(format!("{origin}{portal_path}"))
}

pub fn open_external_url(url: &str) -> bool {
    if !(url.starts_with("https://") || url.starts_with("http://127.0.0.1"))
        || url.contains(['&', '|', '<', '>', '^', '%', '"', '\'', '\r', '\n'])
    {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", url])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("xdg-open")
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
    }
}

type Result<T> = std::result::Result<T, &'static str>;

pub const PLATFORM: &str = if cfg!(target_os = "windows") {
    "windows"
} else {
    "linux"
};

pub fn user_agent() -> String {
    let ver = env!("CARGO_PKG_VERSION");
    if cfg!(target_os = "windows") {
        format!("{}{ver} (Windows)", loader_api::obf!("Loader/"))
    } else {
        format!("{}{ver} (Linux)", loader_api::obf!("Loader/"))
    }
}

pub fn client() -> ApiClient {
    ApiClient::from_env(user_agent())
}

pub fn device_info() -> Value {
    let host = fs::read_to_string(loader_api::obf!("/etc/hostname"))
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .or_else(|| std::env::var("HOSTNAME").ok());
    let os_user = std::env::var("USER")
        .ok()
        .or_else(|| std::env::var("USERNAME").ok());
    json!({
        "client": "Loader",
        "version": env!("CARGO_PKG_VERSION"),
        "os": PLATFORM,
        "arch": std::env::consts::ARCH,
        "host": host,
        "os_user": os_user
    })
}

pub enum AuthPayload {
    Credentials {
        nick: String,
        password: String,
        invite: Option<String>,
        remember: bool,
    },
    Remember {
        remember_token: String,
    },
    Logout {
        remember_token: Option<String>,
    },
    CatalogOnly,
}

impl Drop for AuthPayload {
    fn drop(&mut self) {
        match self {
            Self::Credentials {
                password, invite, ..
            } => {
                obf::zeroize_string(password);
                if let Some(inv) = invite {
                    obf::zeroize_string(inv);
                }
            }
            Self::Remember { remember_token } => obf::zeroize_string(remember_token),
            Self::Logout {
                remember_token: Some(rt),
            } => obf::zeroize_string(rt),
            _ => {}
        }
    }
}

impl Session {
    pub fn request(mut self, route: ClientRoute, mut payload: AuthPayload) -> Result<Self> {
        let api = client();
        match (route, &mut payload) {
            (ClientRoute::Logout, AuthPayload::Logout { remember_token }) => {
                let result = api.logout(
                    &self.token,
                    &LogoutRequest {
                        remember_token: remember_token.take(),
                    },
                );
                obf::zeroize_string(&mut self.token);
                result.map_err(ApiError::message)?;
                return Ok(Self::default());
            }
            (
                ClientRoute::Login | ClientRoute::Register,
                AuthPayload::Credentials {
                    nick,
                    password,
                    invite,
                    remember,
                },
            ) => {
                let auth = api
                    .auth(
                        route,
                        &AuthRequest {
                            remember_format: loader_api::REMEMBER_FORMAT_VERSION,
                            nick: std::mem::take(nick),
                            password: std::mem::take(password),
                            invite: invite.take(),
                            remember: *remember,
                            platform: PLATFORM.to_owned(),
                            device: device_info(),
                        },
                    )
                    .map_err(ApiError::message)?;
                self.token = auth.token;
                if let Some(n) = auth.nick {
                    self.nick = n;
                }
                self.rotated_remember = auth.remember_token;
            }
            (ClientRoute::RememberLogin, AuthPayload::Remember { remember_token }) => {
                let auth = api
                    .remember_login(&RememberLoginRequest {
                        remember_token: std::mem::take(remember_token),
                        platform: PLATFORM.to_owned(),
                        device: device_info(),
                    })
                    .map_err(ApiError::message)?;
                self.token = auth.token;
                if let Some(n) = auth.nick {
                    self.nick = n;
                }
                self.rotated_remember = auth.remember_token;
            }
            (ClientRoute::Catalog, AuthPayload::CatalogOnly) => {
                self.rotated_remember = None;
            }
            _ => return Err("Invalid request"),
        }
        let catalog = api.catalog(&self.token).map_err(ApiError::message)?;
        self.apply_catalog(catalog)
    }

    pub fn apply_catalog(self, parsed: CatalogResponse) -> Result<Self> {
        let mut items = BTreeMap::new();
        for v in parsed.items {
            items.insert(
                v.id,
                CatalogItem {
                    title: v.title,
                    available: v.available,
                    has_scripts: v.has_scripts,
                },
            );
        }
        Ok(Self {
            items,
            role: parsed.role,
            nick: self.nick,
            portal_path: parsed.portal_path,
            rotated_remember: self.rotated_remember,
            token: self.token,
        })
    }
}

pub struct TempWorkspace {
    pub dir: PathBuf,
    guard: Option<tempfile::TempDir>,
    keep: bool,
}
impl TempWorkspace {
    pub fn create() -> Result<Self> {
        let mut builder = tempfile::Builder::new();
        builder.prefix("loader-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        let guard = builder.tempdir().map_err(|_| "Workspace creation failed")?;
        Ok(Self {
            dir: guard.path().to_owned(),
            guard: Some(guard),
            keep: false,
        })
    }
}
impl Drop for TempWorkspace {
    fn drop(&mut self) {
        if let Some(guard) = self.guard.take() {
            if self.keep {
                let _ = guard.keep();
            } else if guard.close().is_err() {
                eprintln!("Could not remove temporary workspace");
            }
        }
    }
}

fn safe_join(root: &Path, rel: &str) -> Result<PathBuf> {
    if rel.is_empty() || rel.contains('\\') || rel.contains(':') {
        return Err("Invalid file path");
    }
    let mut out = root.to_path_buf();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(p) => out.push(p),
            _ => return Err("Invalid file path"),
        }
    }
    Ok(out)
}

struct HashingSink<W: Write> {
    inner: W,
    hasher: Sha256,
}

impl<W: Write> HashingSink<W> {
    fn new(inner: W) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
        }
    }

    fn finish(mut self) -> std::io::Result<(W, String)> {
        self.inner.flush()?;
        let sha = hex_encode(&self.hasher.finalize());
        Ok((self.inner, sha))
    }
}

impl<W: Write> Write for HashingSink<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hasher.update(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

pub fn execute_unit(token: &str, id: &str) -> Result<()> {
    if loader_api::protection::debugger_present() {
        return Err("Launch failed");
    }
    let api = client();
    let manifest = api
        .prepare_run(
            token,
            &RunRequest {
                id: id.to_owned(),
                device: device_info(),
            },
        )
        .map_err(ApiError::message)?;

    #[cfg(target_os = "linux")]
    if manifest.unit.kind == "exec"
        && manifest.unit.memexec
        && manifest.unit.cleanup != "keep"
        && manifest.files.len() == 1
        && manifest.files[0].path == manifest.unit.entry
    {
        let f = &manifest.files[0];
        let buf = Vec::with_capacity(f.size.min(64 * 1024 * 1024) as usize);
        let mut sink = HashingSink::new(buf);
        let total = api
            .stream_blob(token, id, &f.blob, f.size, &mut sink)
            .map_err(ApiError::message)?;
        let (mut buf, actual_sha) = sink.finish().map_err(|_| "Integrity check failed")?;
        if total != f.size || buf.len() as u64 != f.size || actual_sha != f.sha256 {
            obf::zeroize_bytes(&mut buf);
            return Err("Integrity check failed");
        }
        if buf.len() >= 4 && &buf[..4] == b"\x7fELF" {
            let status = loader_api::protection::memexec::exec_elf_from_memory(
                &buf,
                &manifest.unit.args,
                None,
            );
            obf::zeroize_bytes(&mut buf);
            return match status {
                Ok(s) if s.success() => Ok(()),
                Ok(_) => Err("Execution failed"),
                Err(e) => Err(e),
            };
        }
        obf::zeroize_bytes(&mut buf);
    }

    let mut work = TempWorkspace::create()?;
    if manifest.unit.cleanup == "keep" {
        work.keep = true;
    }

    for f in &manifest.files {
        let dest = safe_join(&work.dir, &f.path)?;
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|_| "Workspace write failed")?;
        }
        let out = File::create(&dest).map_err(|_| "File create failed")?;
        let mut sink = HashingSink::new(BufWriter::with_capacity(256 * 1024, out));
        let total = api
            .stream_blob(token, id, &f.blob, f.size, &mut sink)
            .map_err(ApiError::message)?;
        let (out, actual_sha) = sink.finish().map_err(|_| "File flush failed")?;
        drop(out);

        #[cfg(unix)]
        {
            use std::io::Read;
            use std::os::unix::fs::PermissionsExt;
            let mut head = [0u8; 4];
            let n = File::open(&dest)
                .and_then(|mut file| file.read(&mut head))
                .unwrap_or(0);
            let is_exec = (n >= 4 && &head[..4] == b"\x7fELF")
                || (n >= 2 && &head[..2] == b"#!")
                || f.path.ends_with(".sh");
            if is_exec {
                let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(0o700));
            }
        }

        if total != f.size || actual_sha != f.sha256 {
            return Err("Integrity check failed");
        }
    }

    let entry_path = safe_join(&work.dir, &manifest.unit.entry)?;
    if !entry_path.exists() {
        return Err("Missing entry file");
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&entry_path, fs::Permissions::from_mode(0o700));
    }

    let mut cmd = build_command(
        &manifest.unit.kind,
        &entry_path,
        &manifest.unit.args,
        manifest.unit.command.as_deref(),
    )?;
    cmd.current_dir(&work.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    loader_api::protection::harden_child(&mut cmd);

    let mut child = cmd.spawn().map_err(|_| "Launch failed")?;
    let status = child.wait().map_err(|_| "Launch failed")?;
    if !status.success() {
        return Err("Execution failed");
    }
    Ok(())
}

fn build_command(
    kind: &str,
    entry_path: &Path,
    args: &[String],
    command: Option<&str>,
) -> Result<Command> {
    if kind == "open" {
        #[cfg(target_os = "windows")]
        {
            let mut c = Command::new("cmd");
            c.arg("/C").arg("start").arg("").arg(entry_path);
            return Ok(c);
        }
        #[cfg(not(target_os = "windows"))]
        {
            let mut c = Command::new("xdg-open");
            c.arg(entry_path);
            return Ok(c);
        }
    }

    if kind == "shell" {
        let line = match command {
            Some(c) if !c.trim().is_empty() => c.to_owned(),
            _ => {
                let name = entry_path.to_string_lossy();
                if args.is_empty() {
                    format!("\"{name}\"")
                } else {
                    let joined = args
                        .iter()
                        .map(|a| format!("\"{}\"", a.replace('"', "\\\"")))
                        .collect::<Vec<_>>()
                        .join(" ");
                    format!("\"{name}\" {joined}")
                }
            }
        };
        #[cfg(target_os = "windows")]
        {
            let mut c = Command::new("cmd");
            c.arg("/C").arg(line);
            return Ok(c);
        }
        #[cfg(not(target_os = "windows"))]
        {
            let mut c = Command::new("sh");
            c.arg("-c").arg(line);
            return Ok(c);
        }
    }

    let ext = entry_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    #[cfg(target_os = "windows")]
    {
        if ext == "ps1" {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(entry_path)
                .args(args);
            return Ok(c);
        }
        if ext == "bat" || ext == "cmd" {
            let mut c = Command::new("cmd");
            c.arg("/C").arg(entry_path).args(args);
            return Ok(c);
        }
    }

    #[cfg(not(target_os = "windows"))]
    if ext == "sh" {
        let mut c = Command::new("sh");
        c.arg(entry_path).args(args);
        return Ok(c);
    }

    let mut c = Command::new(entry_path);
    c.args(args);
    Ok(c)
}

pub fn fetch_scripts(token: &str, id: &str) -> Result<Vec<(String, String)>> {
    let api = client();
    let origin = api.endpoint().origin().to_owned();
    let response = api
        .scripts(token, &ScriptsRequest { id: id.to_owned() })
        .map_err(ApiError::message)?;
    Ok(response
        .scripts
        .into_iter()
        .map(|script| (script.path, format!("{origin}{}", script.url)))
        .collect())
}

pub type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;

pub fn spawn_run(token: String, id: String, wake: Wake) -> mpsc::Receiver<Result<()>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let res = execute_unit(&token, &id);
        let _ = tx.send(res);
        wake();
    });
    rx
}

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};

pub const SIZE: u32 = 16;

pub type Pixels = Vec<[u8; 3]>;

pub struct Avatars {
    map: HashMap<String, Option<Pixels>>,
    pending: HashSet<String>,
    tried: HashSet<String>,
    tx: Sender<(String, Option<Option<Pixels>>)>,
    rx: Receiver<(String, Option<Option<Pixels>>)>,
}

impl Avatars {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Avatars { map: HashMap::new(), pending: HashSet::new(), tried: HashSet::new(), tx, rx }
    }

    pub fn request(&mut self, email: &str, sha: String, slug: Option<String>) {
        if self.map.contains_key(email) || self.tried.contains(&sha) || !self.pending.insert(email.to_string()) {
            return;
        }
        self.tried.insert(sha.clone());
        let tx = self.tx.clone();
        let email = email.to_string();
        std::thread::spawn(move || {
            let pixels = load(&email, &sha, slug.as_deref());
            let _ = tx.send((email, pixels));
        });
    }

    pub fn get(&self, email: &str) -> Option<&Pixels> {
        self.map.get(email)?.as_ref()
    }

    pub fn is_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn drain(&mut self) -> bool {
        let mut any = false;
        while let Ok((email, pixels)) = self.rx.try_recv() {
            self.pending.remove(&email);
            if let Some(pixels) = pixels {
                self.map.insert(email, pixels);
            }
            any = true;
        }
        any
    }
}

fn cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(base.join("mg").join("avatars"))
}

fn load(email: &str, sha: &str, slug: Option<&str>) -> Option<Option<Pixels>> {
    let Some(dir) = cache_dir() else { return Some(None) };
    let key: String = email.chars().map(|c| if c.is_ascii_alphanumeric() || "@.+-_".contains(c) { c } else { '_' }).collect();
    let file = dir.join(format!("{key}.img"));
    let missing = dir.join(format!("{key}.none"));
    if missing.exists() {
        return Some(None);
    }
    let bytes = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(_) => {
            std::fs::create_dir_all(&dir).ok()?;
            let found = url(email, sha, slug).ok()?;
            let Some(url) = found else {
                let _ = std::fs::write(&missing, "");
                return Some(None);
            };
            let bytes = fetch(&url)?;
            std::fs::write(&file, &bytes).ok()?;
            bytes
        }
    };
    let Ok(image) = image::load_from_memory(&bytes) else { return Some(None) };
    let image = image::imageops::resize(&image.to_rgb8(), SIZE, SIZE, image::imageops::FilterType::Triangle);
    Some(Some(image.pixels().map(|p| p.0).collect()))
}

fn url(email: &str, sha: &str, slug: Option<&str>) -> Result<Option<String>, ()> {
    if let Some(user) = email.strip_suffix("@users.noreply.github.com") {
        return Ok(Some(match user.split_once('+') {
            Some((id, _)) => format!("https://avatars.githubusercontent.com/u/{id}?s=64"),
            None => format!("https://github.com/{user}.png?size=64"),
        }));
    }
    let Some(slug) = slug else { return Ok(None) };
    let out = Command::new("gh")
        .args(["api", &format!("repos/{slug}/commits/{sha}"), "--jq", ".author.avatar_url"])
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| ())?;
    if !out.status.success() {
        return Err(());
    }
    let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(url.starts_with("https://").then(|| format!("{url}&s=64")))
}

fn fetch(url: &str) -> Option<Vec<u8>> {
    let out = Command::new("curl")
        .args(["-sfL", "--max-time", "10", url])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    (out.status.success() && !out.stdout.is_empty()).then_some(out.stdout)
}

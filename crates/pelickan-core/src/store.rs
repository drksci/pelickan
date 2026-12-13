//! Local state shared by the terminal and (later) the desktop app:
//! installed sites, approved file hosts, portal sessions, folders.
//!
//! Plain JSON files in the data folder for now. The SQLite cache and the
//! stored download queue come next (`docs/HANDOVER.md`).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::fetch::PortalSession;
use crate::registry;
use crate::template::Template;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("file error at {path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("could not read {path}: {source}")]
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("no site called `{0}` is installed (see `pelickan sites`)")]
    UnknownSite(String),
    #[error("no site is installed; add one with `pelickan sites add <url>`")]
    NoSites,
    #[error("{0}")]
    Template(#[from] crate::template::TemplateError),
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> StoreError + '_ {
    move |source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Where Pelickan keeps its data and puts downloads.
#[derive(Debug, Clone)]
pub struct Dirs {
    pub data: PathBuf,
    pub downloads: PathBuf,
}

impl Dirs {
    /// OS defaults, overridden by arguments or `PELICKAN_DOWNLOAD_DIR`.
    pub fn resolve(data: Option<PathBuf>, downloads: Option<PathBuf>) -> Dirs {
        let pd = directories::ProjectDirs::from("au.id", "drksci", "Pelickan");
        let data = data
            .or_else(|| std::env::var_os("PELICKAN_DATA_DIR").map(PathBuf::from))
            .or_else(|| pd.as_ref().map(|p| p.data_dir().to_path_buf()))
            .unwrap_or_else(|| PathBuf::from(".pelickan"));
        let downloads = downloads
            .or_else(|| std::env::var_os("PELICKAN_DOWNLOAD_DIR").map(PathBuf::from))
            .or_else(|| {
                directories::UserDirs::new().and_then(|u| u.document_dir().map(|d| d.join("Pelickan")))
            })
            .unwrap_or_else(|| PathBuf::from("Pelickan"));
        Dirs { data, downloads }
    }
}

/// One installed site.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledSite {
    pub template: Template,
    /// `builtin`, `registry`, `file` or `probe`.
    pub origin: String,
    /// File hosts the person approved beyond the template's `hosts.files`.
    #[serde(default)]
    pub approved_file_hosts: Vec<String>,
}

impl InstalledSite {
    pub fn id(&self) -> &str {
        &self.template.id
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SitesFile {
    #[serde(default)]
    pub default: Option<String>,
    #[serde(default)]
    pub sites: Vec<InstalledSite>,
}

/// The installed sites, stored in `sites.json`.
pub struct Store {
    path: PathBuf,
    pub file: SitesFile,
}

impl Store {
    /// Open the store. On first run it is seeded with the built-in templates.
    pub fn open(data_dir: &Path) -> Result<Store, StoreError> {
        let path = data_dir.join("sites.json");
        let file = match std::fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str(&s).map_err(|source| StoreError::Json {
                path: path.clone(),
                source,
            })?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => SitesFile {
                default: None,
                sites: registry::built_ins()
                    .into_iter()
                    .map(|template| InstalledSite {
                        template,
                        origin: "builtin".into(),
                        approved_file_hosts: vec![],
                    })
                    .collect(),
            },
            Err(e) => return Err(io(&path)(e)),
        };
        Ok(Store { path, file })
    }

    pub fn save(&self) -> Result<(), StoreError> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(io(dir))?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let body = serde_json::to_string_pretty(&self.file).expect("serialises");
        std::fs::write(&tmp, body).map_err(io(&tmp))?;
        std::fs::rename(&tmp, &self.path).map_err(io(&self.path))
    }

    pub fn sites(&self) -> &[InstalledSite] {
        &self.file.sites
    }

    /// Find a site by id, by a unique id prefix or name word, or by its URL.
    pub fn find(&self, key: &str) -> Result<&InstalledSite, StoreError> {
        let k = key.trim().trim_end_matches('/').to_ascii_lowercase();
        let sites = &self.file.sites;
        if let Some(s) = sites.iter().find(|s| s.id() == k) {
            return Ok(s);
        }
        let url_key = k.trim_start_matches("https://").to_string();
        if let Some(s) = sites.iter().find(|s| {
            s.template
                .site_url()
                .trim_start_matches("https://")
                .eq_ignore_ascii_case(&url_key)
        }) {
            return Ok(s);
        }
        let matches: Vec<&InstalledSite> = sites
            .iter()
            .filter(|s| {
                s.id()
                    .split('.')
                    .any(|p| p == k || p.starts_with(&format!("{k}-")))
                    || s.template
                        .name
                        .to_ascii_lowercase()
                        .split_whitespace()
                        .any(|w| w == k)
            })
            .collect();
        match matches.as_slice() {
            [one] => Ok(one),
            _ => Err(StoreError::UnknownSite(key.to_string())),
        }
    }

    /// The site to act on: the given one, else the default, else the only one.
    pub fn pick(&self, key: Option<&str>) -> Result<&InstalledSite, StoreError> {
        if let Some(k) = key {
            return self.find(k);
        }
        if let Some(d) = &self.file.default {
            if let Ok(s) = self.find(d) {
                return Ok(s);
            }
        }
        match self.file.sites.as_slice() {
            [] => Err(StoreError::NoSites),
            [one] => Ok(one),
            [first, ..] => Ok(first),
        }
    }

    /// Install or replace a site. Returns true if it replaced one.
    pub fn install(&mut self, template: Template, origin: &str) -> bool {
        let id = template.id.clone();
        let approved = self
            .file
            .sites
            .iter()
            .find(|s| s.id() == id)
            .map(|s| s.approved_file_hosts.clone())
            .unwrap_or_default();
        let replaced = self.remove(&id);
        self.file.sites.push(InstalledSite {
            template,
            origin: origin.into(),
            approved_file_hosts: approved,
        });
        replaced
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.file.sites.len();
        self.file.sites.retain(|s| s.id() != id);
        if self.file.default.as_deref() == Some(id) {
            self.file.default = None;
        }
        before != self.file.sites.len()
    }

    pub fn set_default(&mut self, id: &str) -> Result<(), StoreError> {
        let id = self.find(id)?.id().to_string();
        self.file.default = Some(id);
        Ok(())
    }

    pub fn approve_file_host(&mut self, id: &str, host_rule: &str) {
        if let Some(s) = self.file.sites.iter_mut().find(|s| s.id() == id) {
            if !s.approved_file_hosts.iter().any(|h| h == host_rule) {
                s.approved_file_hosts.push(host_rule.to_string());
            }
        }
    }
}

/// A stored portal session: the Cookie header for one portal host.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSession {
    pub authority: String,
    pub cookie: String,
    /// Unix seconds when it was set.
    pub set_at: u64,
}

impl StoredSession {
    pub fn portal_session(&self) -> PortalSession {
        PortalSession::new(&self.authority, self.cookie.clone())
    }
}

/// Sessions live in `sessions/<host>.json`, readable only by the user.
pub struct Sessions {
    dir: PathBuf,
}

impl Sessions {
    pub fn new(data_dir: &Path) -> Sessions {
        Sessions {
            dir: data_dir.join("sessions"),
        }
    }

    fn path(&self, authority: &str) -> PathBuf {
        let safe: String = authority
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.dir.join(format!("{safe}.json"))
    }

    pub fn get(&self, authority: &str) -> Option<StoredSession> {
        let s = std::fs::read_to_string(self.path(authority)).ok()?;
        serde_json::from_str(&s).ok()
    }

    pub fn set(&self, authority: &str, cookie: &str) -> Result<StoredSession, StoreError> {
        std::fs::create_dir_all(&self.dir).map_err(io(&self.dir))?;
        let s = StoredSession {
            authority: authority.to_ascii_lowercase(),
            // A pasted header may carry the `Cookie:` name and line breaks.
            cookie: cookie
                .trim()
                .trim_start_matches("Cookie:")
                .trim_start_matches("cookie:")
                .split(['\r', '\n'])
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(" "),
            set_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        };
        let path = self.path(authority);
        write_private(&path, serde_json::to_string(&s).expect("serialises").as_bytes())?;
        Ok(s)
    }

    pub fn clear(&self, authority: &str) -> Result<bool, StoreError> {
        let path = self.path(authority);
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(io(&path)(e)),
        }
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(io(path))?;
        f.write_all(bytes).map_err(io(path))
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, bytes).map_err(io(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_seeds_built_ins_and_finds_by_name() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path()).unwrap();
        assert!(store.sites().iter().any(|s| s.id() == "au.qld.gsq-reports"));
        assert_eq!(store.find("gsq").unwrap().id(), "au.qld.gsq-reports");
        assert_eq!(store.find("https://data.gov.au/").unwrap().id(), "au.gov.data");
        assert!(store.find("nope").is_err());
        store.set_default("au.gov.data").unwrap();
        store.approve_file_host("au.gov.data", "files.example.org");
        store.save().unwrap();
        let again = Store::open(dir.path()).unwrap();
        assert_eq!(again.pick(None).unwrap().id(), "au.gov.data");
        assert_eq!(
            again.find("au.gov.data").unwrap().approved_file_hosts,
            vec!["files.example.org"]
        );
    }

    #[test]
    fn sessions_are_private_and_cleaned() {
        let dir = tempfile::tempdir().unwrap();
        let s = Sessions::new(dir.path());
        let got = s.set("portal.example.org", "Cookie: a=1;\n b=2\n").unwrap();
        assert_eq!(got.cookie, "a=1; b=2");
        assert_eq!(s.get("portal.example.org").unwrap().cookie, "a=1; b=2");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(s.path("portal.example.org"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert!(s.clear("portal.example.org").unwrap());
        assert!(s.get("portal.example.org").is_none());
    }
}

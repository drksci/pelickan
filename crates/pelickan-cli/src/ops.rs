//! Operations shared by the CLI and the TUI: planning a get and running
//! one file of it.

use std::path::{Path, PathBuf};

use pelickan_core::fetch::{self, FetchClient, FetchError, PortalSession, Progress, Resolution, SitePolicy};
use pelickan_core::paths;
use pelickan_core::store::Sessions;
use pelickan_core::template::SessionMode;
use pelickan_core::{Dataset, Resource, Site, Size};
use url::Url;

/// The folder under the download root for a site: its template id.
pub fn site_dir(t: &pelickan_core::Template) -> String {
    paths::sanitize_segment(&t.id)
}

/// One file to get.
#[derive(Debug, Clone)]
pub struct FileJob {
    pub dataset_name: String,
    pub label: String,
    pub link: Option<Url>,
    pub dest: PathBuf,
    pub size: Option<Size>,
}

/// Plan the files of a dataset. `formats` (upper case) limits by format.
pub fn plan_dataset(
    site: &Site,
    root: &Path,
    collection_slug: Option<&str>,
    d: &Dataset,
    pick: impl Fn(usize, &Resource) -> bool,
) -> Vec<FileJob> {
    let slug = collection_slug
        .map(str::to_string)
        .unwrap_or_else(|| site.collection_slug_for(d));
    d.resources()
        .into_iter()
        .enumerate()
        .filter(|(i, r)| pick(*i, r))
        .filter_map(|(_, r)| {
            let dest = paths::layout_path(&site.template, root, &slug, d, &r).ok()?;
            Some(FileJob {
                dataset_name: d.name().to_string(),
                label: paths::file_name(&r),
                link: site.file_link(&r),
                dest,
                size: r.size(site.template.size_field()),
            })
        })
        .collect()
}

/// Hosts a plan would contact that the site does not allow yet.
pub fn new_hosts(policy: &SitePolicy, jobs: &[FileJob]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for j in jobs {
        if let Some(u) = &j.link {
            if !policy.allows(u) {
                let h = fetch::host_rule_for(u);
                if !out.contains(&h) {
                    out.push(h);
                }
            }
        }
    }
    out
}

/// How one file ended.
#[derive(Debug, Clone)]
pub enum Outcome {
    Done {
        bytes: u64,
        resumed_from: u64,
    },
    AlreadyThere,
    /// The portal wants a person to clear a check at this URL.
    NeedsPerson {
        at: Url,
    },
    /// The link or a redirect goes to a host the site does not list.
    NewHost {
        rule: String,
    },
    Unavailable {
        status: u16,
    },
    NoLink,
    Failed(String),
}

/// The session to send for a site, if its template allows one and the
/// person has set it.
pub fn session_for(site: &Site, sessions: &Sessions) -> Option<PortalSession> {
    if site.template.session_mode() != SessionMode::Browser {
        return None;
    }
    let host = Url::parse(site.template.site_url())
        .ok()?
        .host_str()?
        .to_ascii_lowercase();
    sessions.get(&host).map(|s| s.portal_session())
}

/// Get one file: skip it if it is already on disk, else resolve and download.
pub async fn run_job(
    client: &FetchClient,
    policy: &SitePolicy,
    session: Option<&PortalSession>,
    job: &FileJob,
    on_progress: &mut (dyn FnMut(Progress) + Send),
) -> Outcome {
    let Some(link) = &job.link else {
        return Outcome::NoLink;
    };
    if job.dest.exists() {
        return Outcome::AlreadyThere;
    }
    match fetch::get_with_progress(client, policy, link, session, &job.dest, on_progress).await {
        Ok(d) => Outcome::Done {
            bytes: d.bytes,
            resumed_from: d.resumed_from,
        },
        Err(FetchError::NotResolved(Resolution::Challenge { at, .. })) => Outcome::NeedsPerson { at },
        Err(FetchError::NotResolved(Resolution::HostNotAllowed(u))) => Outcome::NewHost {
            rule: fetch::host_rule_for(&u),
        },
        Err(FetchError::NotResolved(Resolution::Unavailable { status, .. })) => {
            Outcome::Unavailable { status }
        }
        Err(e) => Outcome::Failed(e.to_string()),
    }
}

//! Operations shared by the CLI and the TUI: planning a get and running
//! one file of it.

use std::path::{Path, PathBuf};

use crate::fetch::{self, FetchClient, FetchError, PortalSession, Progress, Resolution, SitePolicy};
use crate::paths;
use crate::queue::{Job, JobState, NewJob};
use crate::store::Sessions;
use crate::template::SessionMode;
use crate::{Dataset, Resource, Site, Size};
use url::Url;

/// The folder under the download root for a site: its template id.
pub fn site_dir(t: &crate::Template) -> String {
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

impl FileJob {
    /// The queue row for this job.
    pub fn to_queue(&self, site_id: &str) -> NewJob {
        NewJob {
            site_id: site_id.to_string(),
            dataset: self.dataset_name.clone(),
            label: self.label.clone(),
            link: self.link.as_ref().map(|u| u.to_string()),
            dest: self.dest.clone(),
            size: self.size.map(|s| s.bytes()),
            size_estimated: matches!(self.size, Some(Size::Estimate(_))),
        }
    }

    /// A job read back from the queue.
    pub fn from_queue(j: &Job) -> FileJob {
        FileJob {
            dataset_name: j.dataset.clone(),
            label: j.label.clone(),
            link: j.link.as_deref().and_then(|l| Url::parse(l).ok()),
            dest: j.dest.clone(),
            size: j.size.map(|b| {
                if j.size_estimated {
                    Size::Estimate(b)
                } else {
                    Size::Exact(b)
                }
            }),
        }
    }
}

pub fn new_queue_job(site_id: &str, j: &FileJob) -> NewJob {
    j.to_queue(site_id)
}

/// The queue state, and an error message, for an outcome.
pub fn state_of(o: &Outcome) -> (JobState, Option<String>) {
    match o {
        Outcome::Done { .. } | Outcome::AlreadyThere => (JobState::Done, None),
        Outcome::NeedsPerson { .. } => (JobState::NeedsPerson, None),
        Outcome::NewHost { rule } => (JobState::BlockedHost, Some(rule.clone())),
        Outcome::Unavailable { status } => (JobState::Failed, Some(format!("HTTP {status}"))),
        Outcome::NoLink => (JobState::Failed, Some("no link".into())),
        Outcome::NoSpace(_) | Outcome::Held(_) => (JobState::Queued, None),
        Outcome::Busy(e) | Outcome::Failed(e) => (JobState::Failed, Some(e.clone())),
    }
}

/// Plan the files of a dataset. `formats` (upper case) limits by format.
pub fn plan_dataset(
    site: &Site,
    root: &Path,
    collection_slug: Option<&str>,
    d: &Dataset,
    pick: impl Fn(usize, &Resource) -> bool,
) -> Vec<FileJob> {
    plan_dataset_to(site, root, collection_slug, d, None, pick)
}

/// Like [`plan_dataset`], with an optional destination pattern (`get --to`)
/// replacing the template's layout.
pub fn plan_dataset_to(
    site: &Site,
    root: &Path,
    collection_slug: Option<&str>,
    d: &Dataset,
    to: Option<&str>,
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
            let dest = match to {
                Some(l) => {
                    let ctx = paths::file_context(&site.template, &slug, d, &r);
                    paths::override_path(l, root, &ctx).ok()?
                }
                None => paths::layout_path(&site.template, root, &slug, d, &r).ok()?,
            };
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

/// What a bulk plan walks: a collection, a search, filters, a date.
#[derive(Default)]
pub struct BulkQuery<'a> {
    pub collection: Option<&'a crate::Collection>,
    pub text: Option<&'a str>,
    pub filters: Vec<(String, String)>,
    pub since: Option<&'a str>,
    /// Destination pattern override (`get --to`).
    pub to: Option<&'a str>,
}

/// Plan every file of every dataset a query matches, page by page. At most
/// `max` datasets are walked. `progress(page, pages)` runs before each
/// page. Returns the jobs and how many datasets were walked.
pub async fn plan_bulk(
    site: &Site,
    root: &Path,
    q: &BulkQuery<'_>,
    max: u64,
    pick: &(dyn Fn(&Resource) -> bool + Sync),
    mut progress: impl FnMut(u64, u64),
) -> Result<(Vec<FileJob>, u64), crate::CkanError> {
    let slug = q.collection.map(|c| c.slug.clone());
    let rows = site.template.page_size();
    let mut jobs = Vec::new();
    let mut seen = 0u64;
    let mut page = 0;
    loop {
        let r = site
            .datasets(&crate::DatasetQuery {
                collection: q.collection,
                text: q.text,
                filters: q.filters.clone(),
                since: q.since,
                page,
                rows: Some(rows),
                ..Default::default()
            })
            .await?;
        progress(page + 1, r.count.div_ceil(rows as u64).max(1));
        for d in &r.results {
            if seen >= max {
                break;
            }
            jobs.extend(plan_dataset_to(site, root, slug.as_deref(), d, q.to, |_, r| {
                pick(r)
            }));
            seen += 1;
        }
        page += 1;
        if r.results.is_empty() || seen >= max || page * rows as u64 >= r.count {
            break;
        }
    }
    Ok((jobs, seen))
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
    /// The server was busy (429, 5xx) or the connection kept dropping, even
    /// after a few quick retries. Worth trying again later, not a fault of
    /// the file.
    Busy(String),
    /// The drive would not keep its spare room with this file on it (or
    /// writing failed because it is full). The file waits in the queue.
    NoSpace(crate::space::Short),
    /// The file's library is moving, or its drive is not connected. The
    /// file waits in the queue.
    Held(String),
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

/// The portal's own page for a dataset, to open in a browser.
pub fn portal_page(site: &crate::Site, dataset_name: &str) -> String {
    format!("{}/dataset/{}", site.template.site_url(), dataset_name)
}

/// What to tell a person when the portal refuses a file (403 and kin).
pub fn unavailable_text(status: u16, page: &str) -> String {
    format!("the portal refused this file (HTTP {status}); open it in your browser: {page}")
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
    if let Some(h) = crate::library::guard(&job.dest) {
        return Outcome::Held(h.to_string());
    }
    let have = std::fs::metadata(fetch::part_path(&job.dest))
        .map(|m| m.len())
        .unwrap_or(0);
    let need = job.size.map(|s| s.bytes()).unwrap_or(0).saturating_sub(have);
    if let Err(short) = crate::space::check(&job.dest, need) {
        return Outcome::NoSpace(short);
    }
    let _active = crate::library::active(&job.dest);
    match fetch::get_with_retry(
        client,
        policy,
        link,
        session,
        &job.dest,
        on_progress,
        &fetch::RetryPolicy::default(),
    )
    .await
    {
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
        Err(e @ (FetchError::Http(_) | FetchError::Status { .. })) if fetch::is_transient(&e) => {
            Outcome::Busy(fetch::redact_urls(&e.to_string()))
        }
        Err(FetchError::Io(e)) if crate::space::is_disk_full(&e) => {
            let free = crate::space::free(&job.dest).unwrap_or(0);
            let total = crate::space::total(&job.dest).unwrap_or(0);
            Outcome::NoSpace(crate::space::Short {
                need,
                free,
                reserve: crate::space::reserve(total),
                at: job.dest.parent().unwrap_or(&job.dest).to_path_buf(),
            })
        }
        Err(e) => Outcome::Failed(fetch::redact_urls(&e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_survives_the_queue_round_trip() {
        let j = FileJob {
            dataset_name: "cr1".into(),
            label: "a.pdf".into(),
            link: Url::parse("https://example.org/a.pdf").ok(),
            dest: PathBuf::from("/tmp/a.pdf"),
            size: Some(Size::Estimate(1024)),
        };
        let q = crate::queue::Queue::open_in_memory().unwrap();
        let id = q.enqueue(&j.to_queue("site")).unwrap();
        let back = FileJob::from_queue(&q.list(None, &[]).unwrap()[0]);
        assert_eq!(back.link, j.link);
        assert_eq!(back.dest, j.dest);
        assert_eq!(back.size, j.size);
        assert!(id > 0);
    }

    #[test]
    fn outcomes_map_to_states() {
        assert_eq!(state_of(&Outcome::AlreadyThere).0, JobState::Done);
        assert_eq!(state_of(&Outcome::NoLink).0, JobState::Failed);
        let (s, e) = state_of(&Outcome::NewHost {
            rule: "h.example".into(),
        });
        assert_eq!((s, e.as_deref()), (JobState::BlockedHost, Some("h.example")));
    }
}

//! "What is on this portal?" in one second: dataset count, top organisations,
//! top formats, newest and oldest change. Read-only, a few tiny requests
//! (`rows=0` plus one-row sorts), cached for a day in the data folder.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::ckan::{CkanError, Search};
use crate::site::Site;

/// How long a cached overview is reused, in seconds.
pub const TTL_SECS: u64 = 24 * 60 * 60;
const TOP: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Counted {
    pub name: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PortalStats {
    pub site: String,
    pub datasets: u64,
    pub organisations: Vec<Counted>,
    pub formats: Vec<Counted>,
    /// `metadata_modified` of the most recently changed dataset.
    pub newest: Option<String>,
    /// `metadata_modified` of the longest-unchanged dataset.
    pub oldest: Option<String>,
    /// Unix seconds when this was fetched.
    pub fetched_at: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Date part of an ISO timestamp.
fn day(s: &str) -> String {
    s.get(..10).unwrap_or(s).to_string()
}

impl PortalStats {
    pub fn age_secs(&self) -> u64 {
        now().saturating_sub(self.fetched_at)
    }

    /// Plain lines for a terminal or a card.
    pub fn lines(&self) -> Vec<String> {
        let list = |v: &[Counted]| {
            v.iter()
                .map(|c| format!("{} ({})", c.name, c.count))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut out = vec![format!("{} datasets", self.datasets)];
        if !self.organisations.is_empty() {
            out.push(format!("Top organisations: {}", list(&self.organisations)));
        }
        if !self.formats.is_empty() {
            out.push(format!("Top formats: {}", list(&self.formats)));
        }
        if let (Some(o), Some(n)) = (&self.oldest, &self.newest) {
            out.push(format!("Changed between {} and {}", day(o), day(n)));
        }
        out
    }
}

fn path(dir: &Path, site_id: &str) -> PathBuf {
    let safe: String = site_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    dir.join("stats").join(format!("{safe}.json"))
}

/// The cached overview, if there is one younger than [`TTL_SECS`].
pub fn cached(data_dir: &Path, site_id: &str) -> Option<PortalStats> {
    let s: PortalStats = serde_json::from_slice(&std::fs::read(path(data_dir, site_id)).ok()?).ok()?;
    (s.age_secs() < TTL_SECS).then_some(s)
}

fn save(data_dir: &Path, s: &PortalStats) {
    let p = path(data_dir, &s.site);
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(b) = serde_json::to_vec_pretty(s) {
        let _ = std::fs::write(p, b);
    }
}

/// Fetch the overview from the portal (ignores the cache), and cache it.
pub async fn fetch(site: &Site, data_dir: &Path) -> Result<PortalStats, CkanError> {
    let newest = site
        .ckan
        .package_search(&Search {
            rows: 1,
            sort: Some("metadata_modified desc".into()),
            facet_fields: vec!["organization".into(), "res_format".into()],
            facet_limit: Some(TOP as i32),
            ..Default::default()
        })
        .await?;
    // Oldest is a nicety: a portal that refuses the sort still gets its card.
    let oldest = site
        .ckan
        .package_search(&Search {
            rows: 1,
            sort: Some("metadata_modified asc".into()),
            ..Default::default()
        })
        .await
        .ok();
    let modified =
        |r: &crate::ckan::SearchResult| r.results.first().and_then(|d| d.modified()).map(String::from);
    let top = |field: &str| -> Vec<Counted> {
        newest
            .facets
            .iter()
            .find(|(f, _)| f == field)
            .map(|(_, items)| {
                items
                    .iter()
                    .take(TOP)
                    .map(|i| Counted {
                        name: i.label().to_string(),
                        count: i.count,
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let stats = PortalStats {
        site: site.template.id.clone(),
        datasets: newest.count,
        organisations: top("organization"),
        formats: top("res_format"),
        newest: modified(&newest),
        oldest: oldest.as_ref().and_then(modified),
        fetched_at: now(),
    };
    save(data_dir, &stats);
    Ok(stats)
}

/// Cached if fresh, otherwise fetched.
pub async fn get(site: &Site, data_dir: &Path) -> Result<PortalStats, CkanError> {
    match cached(data_dir, &site.template.id) {
        Some(s) => Ok(s),
        None => fetch(site, data_dir).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PortalStats {
        PortalStats {
            site: "x".into(),
            datasets: 12,
            organisations: vec![Counted {
                name: "Mines".into(),
                count: 9,
            }],
            formats: vec![
                Counted {
                    name: "PDF".into(),
                    count: 7,
                },
                Counted {
                    name: "CSV".into(),
                    count: 2,
                },
            ],
            newest: Some("2026-12-01T01:02:03".into()),
            oldest: Some("2010-01-05T00:00:00".into()),
            fetched_at: now(),
        }
    }

    #[test]
    fn lines_read_plainly() {
        let l = sample().lines();
        assert_eq!(l[0], "12 datasets");
        assert_eq!(l[2], "Top formats: PDF (7), CSV (2)");
        assert_eq!(l[3], "Changed between 2010-01-05 and 2026-12-01");
    }

    #[test]
    fn cache_round_trip_and_expiry() {
        let dir = std::env::temp_dir().join(format!("pelickan-stats-{}", std::process::id()));
        let mut s = sample();
        save(&dir, &s);
        assert_eq!(cached(&dir, "x"), Some(s.clone()));
        s.fetched_at = now() - TTL_SECS - 5;
        save(&dir, &s);
        assert_eq!(cached(&dir, "x"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

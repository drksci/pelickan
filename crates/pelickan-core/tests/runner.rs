//! The desktop download queue against a mock portal that starts asking for a
//! person halfway through a big get, then stops asking a while later. This is
//! the shape of a long GSQ run that "stalls halfway" (16 December 2026).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use pelickan_core::ops::FileJob;
use pelickan_core::queue::{JobState, Queue};
use pelickan_core::runner;
use pelickan_core::template::Template;
use pelickan_core::Site;
use url::Url;
use wiremock::matchers::{method, path_regex};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const BODY: &[u8] = b"%PDF-1.6 a mining journal issue from a mock portal";

/// The portal's `/download/` hop: a redirect to the file, except for a run of
/// requests in the middle, which get the AWS WAF challenge.
struct Portal {
    hits: Arc<AtomicUsize>,
    challenge_from: usize,
    challenge_for: usize,
    /// Answer the window with 503 (busy) rather than the WAF check.
    busy: bool,
    files: String,
}
impl wiremock::Respond for Portal {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let n = self.hits.fetch_add(1, Ordering::SeqCst);
        if n >= self.challenge_from && n < self.challenge_from + self.challenge_for {
            if self.busy {
                return ResponseTemplate::new(503);
            }
            return ResponseTemplate::new(202).insert_header("x-amzn-waf-action", "challenge");
        }
        let name = req.url.path().rsplit('/').next().unwrap();
        ResponseTemplate::new(302).insert_header("location", format!("{}/f/{name}", self.files).as_str())
    }
}

/// The storage host: serves BODY with Range support, counting full downloads.
struct Files {
    full: Arc<AtomicUsize>,
}
impl wiremock::Respond for Files {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        match req.headers.get("range").and_then(|v| v.to_str().ok()) {
            Some("bytes=0-0") => ResponseTemplate::new(206)
                .insert_header("content-range", format!("bytes 0-0/{}", BODY.len()).as_str())
                .set_body_bytes(&BODY[..1]),
            _ => {
                self.full.fetch_add(1, Ordering::SeqCst);
                ResponseTemplate::new(200).set_body_bytes(BODY)
            }
        }
    }
}

fn authority(server: &MockServer) -> String {
    server.uri().trim_start_matches("http://").to_string()
}

/// Mock servers have plain-HTTP loopback addresses, which the template
/// schema rightly refuses, so this builds the template without the lint.
fn site(portal: &MockServer, files: &MockServer) -> Site {
    let t: Template = serde_json::from_value(serde_json::json!({
            "schema": 1,
            "id": "mock.gsq",
            "version": "1.0.0",
            "name": "Mock GSQ",
            "site": { "url": portal.uri(), "apiPath": "/api/3/action/" },
            "hosts": { "api": [authority(portal)], "files": [format!("{}/f/", authority(files))] },
            "http": { "maxConcurrent": 4 },
            "files": { "link": "download_url", "session": "browser" }
    }))
    .expect("template");
    Site::new(t)
}

struct World {
    portal: MockServer,
    files: MockServer,
    portal_hits: Arc<AtomicUsize>,
    full_downloads: Arc<AtomicUsize>,
    dir: tempfile::TempDir,
}

async fn world(n: usize, challenge_from: usize, challenge_for: usize) -> World {
    world_with(n, challenge_from, challenge_for, false).await
}

async fn world_with(n: usize, challenge_from: usize, challenge_for: usize, busy: bool) -> World {
    let portal = MockServer::start().await;
    let files = MockServer::start().await;
    let portal_hits = Arc::new(AtomicUsize::new(0));
    let full_downloads = Arc::new(AtomicUsize::new(0));
    Mock::given(method("GET"))
        .and(path_regex("^/download/"))
        .respond_with(Portal {
            hits: portal_hits.clone(),
            challenge_from,
            challenge_for,
            busy,
            files: files.uri(),
        })
        .mount(&portal)
        .await;
    Mock::given(method("GET"))
        .and(path_regex("^/f/"))
        .respond_with(Files {
            full: full_downloads.clone(),
        })
        .mount(&files)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let jobs: Vec<FileJob> = (0..n)
        .map(|i| FileJob {
            dataset_name: format!("qmj{i}"),
            label: format!("issue-{i}.pdf"),
            link: Url::parse(&format!("{}/download/issue-{i}.pdf", portal.uri())).ok(),
            dest: dir.path().join("dl").join(format!("issue-{i}.pdf")),
            size: None,
        })
        .collect();
    runner::enqueue(&dir.path().join("data"), "mock.gsq", &jobs).unwrap();
    World {
        portal,
        files,
        portal_hits,
        full_downloads,
        dir,
    }
}

fn count(w: &World, s: JobState) -> usize {
    Queue::open(&w.dir.path().join("data"))
        .unwrap()
        .list(Some("mock.gsq"), &[s])
        .unwrap()
        .len()
}

/// What Sam saw: the run stops at the first challenge, the rest stay queued,
/// and one file is marked as needing a person.
#[tokio::test]
async fn a_challenge_halfway_pauses_the_run() {
    let w = world(12, 6, 3).await;
    let end = runner::run_queue(
        site(&w.portal, &w.files),
        vec![],
        w.dir.path().join("data"),
        Default::default(),
        1,
    )
    .await
    .unwrap();
    assert!(end.paused);
    assert_eq!(count(&w, JobState::Done), 6);
    assert_eq!(count(&w, JobState::Done) + count(&w, JobState::Queued), 12);
    assert_eq!(
        count(&w, JobState::NeedsPerson),
        0,
        "the challenged file goes back in the queue"
    );
    assert_eq!(end.pause, Some(runner::Pause::Check));
}

/// Run the queue again after each pause, the way the desktop app now does
/// on its own (it waits [`runner::pause_wait`] between runs; no wait here).
async fn drain(w: &World, parallel: usize) -> Vec<runner::RunEnd> {
    let mut ends = vec![];
    for _ in 0..20 {
        let end = runner::run_queue(
            site(&w.portal, &w.files),
            vec![],
            w.dir.path().join("data"),
            Default::default(),
            parallel,
        )
        .await
        .unwrap();
        ends.push(end.clone());
        if count(w, JobState::Queued) == 0 {
            break;
        }
        assert!(end.paused, "a run only ends with files queued when it paused");
    }
    ends
}

/// Once the portal stops checking, running the queue again finishes the
/// series, and no file is downloaded twice.
#[tokio::test]
async fn after_a_check_lifts_the_rest_downloads_once_each() {
    let w = world(12, 6, 3).await;
    let ends = drain(&w, 3).await;
    assert_eq!(count(&w, JobState::Done), 12);
    assert_eq!(
        w.full_downloads.load(Ordering::SeqCst),
        12,
        "nothing fetched twice"
    );
    assert!(ends.iter().any(|e| e.pause == Some(runner::Pause::Check)));
    // Every pause was asked about with at most a few requests, not hammered.
    assert!(w.portal_hits.load(Ordering::SeqCst) <= 12 + 3 * 3);
}

/// A busy server (503 after retries) for a stretch: before, every file in
/// the stretch was marked failed and the run went on failing the rest. Now a
/// streak pauses the run, the files go back in the queue, and a later run
/// gets them. One file at a time, so the 12 busy answers fall on exactly
/// three files (four tries each). Slow: each file's retries back off for
/// about 14 seconds.
#[tokio::test]
async fn a_busy_stretch_pauses_and_puts_files_back() {
    let w = world_with(9, 3, 12, true).await;
    let ends = drain(&w, 1).await;
    assert_eq!(ends[0].pause, Some(runner::Pause::Busy));
    assert_eq!(count(&w, JobState::Failed), 0);
    assert_eq!(count(&w, JobState::Done), 9);
    assert_eq!(w.full_downloads.load(Ordering::SeqCst), 9);
}

/// A queue left by an older version, paused at a check and with files failed
/// only because the connection dropped, is put back at start-up; files that
/// are done or failed for good stay as they are.
#[tokio::test]
async fn start_up_puts_back_what_an_older_version_paused() {
    let w = world(5, 100, 0).await;
    let data = w.dir.path().join("data");
    let q = Queue::open(&data).unwrap();
    let ids: Vec<i64> = q.list(None, &[]).unwrap().iter().map(|j| j.id).collect();
    q.set_state(ids[0], JobState::Done, None).unwrap();
    q.set_state(ids[1], JobState::NeedsPerson, None).unwrap();
    q.set_state(ids[2], JobState::Failed, Some("network error: connection reset"))
        .unwrap();
    q.set_state(
        ids[3],
        JobState::Failed,
        Some("HTTP 429 from geoscience.data.qld.gov.au"),
    )
    .unwrap();
    q.set_state(ids[4], JobState::Failed, Some("HTTP 404 from x.org"))
        .unwrap();
    assert_eq!(runner::requeue_paused(&data).unwrap(), 3);
    assert_eq!(count(&w, JobState::Queued), 3);
    assert_eq!(count(&w, JobState::Done), 1);
    assert_eq!(count(&w, JobState::Failed), 1);
}

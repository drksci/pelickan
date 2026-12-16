//! A drive that fills up pauses the queue instead of failing every file, and
//! the queue carries on once there is room. A library whose drive has gone
//! holds its files. (One test: it sets the fake free-space variable.)

use pelickan_core::library::Libraries;
use pelickan_core::ops::FileJob;
use pelickan_core::queue::{JobState, Queue};
use pelickan_core::runner;
use pelickan_core::space;
use pelickan_core::template::Template;
use pelickan_core::{Site, Size};
use url::Url;
use wiremock::matchers::{method, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

const BODY: &[u8] = b"%PDF-1.6 a mining journal issue";

fn site(files: &MockServer) -> Site {
    let host = files.uri().trim_start_matches("http://").to_string();
    let t: Template = serde_json::from_value(serde_json::json!({
        "schema": 1,
        "id": "mock.gsq",
        "version": "1.0.0",
        "name": "Mock GSQ",
        "site": { "url": files.uri(), "apiPath": "/api/3/action/" },
        "hosts": { "api": [host.clone()], "files": [format!("{host}/f/")] },
        "http": { "maxConcurrent": 4 },
        "files": { "link": "download_url" }
    }))
    .expect("template");
    Site::new(t)
}

fn count(data: &std::path::Path, s: JobState) -> usize {
    Queue::open(data).unwrap().list(None, &[s]).unwrap().len()
}

#[tokio::test]
async fn a_full_drive_pauses_and_carries_on() {
    let files = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path_regex("^/f/"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(BODY))
        .mount(&files)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let lib = dir.path().join("Drive/Pelickan");
    std::fs::create_dir_all(&lib).unwrap();
    Libraries::open(&data).add(&lib).unwrap();
    let jobs: Vec<FileJob> = (0..5)
        .map(|i| FileJob {
            dataset_name: format!("qmj{i}"),
            label: format!("issue-{i}.pdf"),
            link: Url::parse(&format!("{}/f/issue-{i}.pdf", files.uri())).ok(),
            dest: lib.join(format!("mock.gsq/j/qmj{i}/issue-{i}.pdf")),
            size: Some(Size::Exact(BODY.len() as u64)),
        })
        .collect();
    runner::enqueue(&data, "mock.gsq", &jobs).unwrap();
    let run = || runner::run_queue(site(&files), vec![], data.clone(), Default::default(), 2);

    // Less free than the spare room: nothing is tried, nothing fails.
    std::env::set_var(space::FAKE_FREE_ENV, "1000");
    let end = run().await.unwrap();
    assert_eq!(end.pause, Some(runner::Pause::Space));
    let short = end.space.expect("the numbers");
    assert_eq!(short.free, 1000);
    assert!(short.reserve >= 1024 * 1024 * 1024);
    assert_eq!(count(&data, JobState::Queued), 5);
    assert_eq!(count(&data, JobState::Failed), 0);

    // Room again: it all comes down.
    std::env::set_var(space::FAKE_FREE_ENV, (100u64 << 30).to_string());
    let end = run().await.unwrap();
    assert_eq!(end.pause, None);
    assert_eq!(count(&data, JobState::Done), 5);

    // A library whose drive is unplugged holds its files: no run writes to
    // a folder that is not there.
    let usb = dir.path().join("USB/Pelickan");
    std::fs::create_dir_all(&usb).unwrap();
    Libraries::open(&data).add(&usb).unwrap();
    let more = vec![FileJob {
        dataset_name: "qmj9".into(),
        label: "issue-9.pdf".into(),
        link: Url::parse(&format!("{}/f/issue-9.pdf", files.uri())).ok(),
        dest: usb.join("mock.gsq/j/qmj9/issue-9.pdf"),
        size: Some(Size::Exact(BODY.len() as u64)),
    }];
    runner::enqueue(&data, "mock.gsq", &more).unwrap();
    std::fs::remove_dir_all(dir.path().join("USB")).unwrap();
    let end = run().await.unwrap();
    assert_eq!((end.tried, end.pause), (0, None));
    assert_eq!(count(&data, JobState::Queued), 1);
    assert!(!usb.exists(), "nothing was written to the missing drive");
}

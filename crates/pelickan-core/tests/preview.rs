//! Previews against a local mock: a ZIP read by range from its end, a CSV
//! read from its start, a host that sends whole files only, and a host the
//! portal does not list.

use std::sync::{Arc, Mutex};

use pelickan_core::fetch::{client, HostRule, SitePolicy};
use pelickan_core::preview::{peek, Peek, PeekError, ARCHIVE_ENTRIES};
use pelickan_core::template::SessionMode;
use url::Url;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

/// Serves `body` honouring `bytes=a-b` and `bytes=-n`, and records ranges.
struct Ranged {
    body: Vec<u8>,
    ranges: bool,
    seen: Arc<Mutex<Vec<String>>>,
}

impl wiremock::Respond for Ranged {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let len = self.body.len();
        let range = req
            .headers
            .get("range")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        self.seen.lock().unwrap().push(range.clone().unwrap_or_default());
        let Some(r) = range.filter(|_| self.ranges) else {
            return ResponseTemplate::new(200).set_body_bytes(self.body.clone());
        };
        let spec = r.trim_start_matches("bytes=");
        let (a, b) = spec.split_once('-').unwrap();
        let (a, b) = if a.is_empty() {
            let n: usize = b.parse().unwrap();
            (len.saturating_sub(n), len - 1)
        } else {
            let a: usize = a.parse().unwrap();
            let b = if b.is_empty() {
                len - 1
            } else {
                b.parse::<usize>().unwrap().min(len - 1)
            };
            (a, b)
        };
        if a >= len {
            return ResponseTemplate::new(416);
        }
        ResponseTemplate::new(206)
            .insert_header("content-range", format!("bytes {a}-{b}/{len}").as_str())
            .set_body_bytes(self.body[a..=b].to_vec())
    }
}

fn policy(server: &MockServer) -> SitePolicy {
    let u = Url::parse(&server.uri()).unwrap();
    SitePolicy {
        api_hosts: vec![],
        file_hosts: vec![HostRule::parse(&format!(
            "{}:{}/",
            u.host_str().unwrap(),
            u.port().unwrap()
        ))],
        session: SessionMode::None,
    }
}

async fn serve(server: &MockServer, at: &str, body: Vec<u8>, ranges: bool) -> Arc<Mutex<Vec<String>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    Mock::given(method("GET"))
        .and(path(at))
        .respond_with(Ranged {
            body,
            ranges,
            seen: seen.clone(),
        })
        .mount(server)
        .await;
    seen
}

/// A stored ZIP with `n` files called `folder/file-0000.txt` and so on.
fn zip(n: usize) -> Vec<u8> {
    let mut body = Vec::new();
    let mut dir = Vec::new();
    for i in 0..n {
        let name = format!("folder/file-{i:04}.txt");
        let data = format!("file {i}\n");
        let off = body.len() as u32;
        let (nl, sz) = (name.len() as u16, data.len() as u32);
        body.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        body.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        body.extend_from_slice(&sz.to_le_bytes());
        body.extend_from_slice(&sz.to_le_bytes());
        body.extend_from_slice(&nl.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body.extend_from_slice(name.as_bytes());
        body.extend_from_slice(data.as_bytes());
        dir.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        dir.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        dir.extend_from_slice(&sz.to_le_bytes());
        dir.extend_from_slice(&sz.to_le_bytes());
        dir.extend_from_slice(&nl.to_le_bytes());
        dir.extend_from_slice(&[0; 12]);
        dir.extend_from_slice(&off.to_le_bytes());
        dir.extend_from_slice(name.as_bytes());
    }
    let (off, len) = (body.len() as u32, dir.len() as u32);
    body.extend_from_slice(&dir);
    body.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    body.extend_from_slice(&[0, 0, 0, 0]);
    body.extend_from_slice(&(n as u16).to_le_bytes());
    body.extend_from_slice(&(n as u16).to_le_bytes());
    body.extend_from_slice(&len.to_le_bytes());
    body.extend_from_slice(&off.to_le_bytes());
    body.extend_from_slice(&0u16.to_le_bytes());
    body
}

#[tokio::test]
async fn zip_contents_are_read_from_the_end() {
    let server = MockServer::start().await;
    // 2000 entries: the directory is bigger than the 64 KiB tail, so a
    // second range fetches the rest of it. Nothing reads the file data.
    let body = zip(2000);
    let seen = serve(&server, "/files/catchments", body.clone(), true).await;
    let link = Url::parse(&format!("{}/files/catchments", server.uri())).unwrap();
    let p = peek(&client(), &policy(&server), &link, None, "zip")
        .await
        .unwrap();
    match p {
        Peek::Archive {
            entries,
            total,
            bytes,
        } => {
            assert_eq!(total, 2000);
            assert_eq!(entries.len(), ARCHIVE_ENTRIES);
            assert_eq!(entries[0].name, "folder/file-0000.txt");
            assert!(bytes > 0);
        }
        other => panic!("{other:?}"),
    }
    let seen = seen.lock().unwrap().clone();
    // resolve's one-byte probe, the tail, then the directory.
    assert_eq!(seen[0], "bytes=0-0");
    assert_eq!(seen[1], "bytes=-65536");
    assert!(seen[2].starts_with("bytes=") && !seen[2].starts_with("bytes=-"));
    assert_eq!(seen.len(), 3);
}

#[tokio::test]
async fn a_zip_without_its_extension_is_sniffed() {
    let server = MockServer::start().await;
    serve(&server, "/f", zip(3), true).await;
    let link = Url::parse(&format!("{}/f", server.uri())).unwrap();
    let p = peek(&client(), &policy(&server), &link, None, "other")
        .await
        .unwrap();
    assert!(matches!(p, Peek::Archive { total: 3, .. }), "{p:?}");
}

#[tokio::test]
async fn csv_shows_its_first_rows() {
    let server = MockServer::start().await;
    let mut csv = String::from("well,depth_m,operator\n");
    for i in 0..10_000 {
        csv.push_str(&format!("Cameron {i},{},\"Smith, J\"\n", 100 + i));
    }
    let seen = serve(&server, "/wells.csv", csv.into_bytes(), true).await;
    let link = Url::parse(&format!("{}/wells.csv", server.uri())).unwrap();
    let p = peek(&client(), &policy(&server), &link, None, "csv")
        .await
        .unwrap();
    match p {
        Peek::Table { header, rows, more } => {
            assert_eq!(header, vec!["well", "depth_m", "operator"]);
            assert_eq!(rows[0], vec!["Cameron 0", "100", "Smith, J"]);
            assert!(more);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(seen.lock().unwrap()[1], "bytes=0-65535");
}

#[tokio::test]
async fn whole_file_hosts_are_read_only_when_small() {
    let server = MockServer::start().await;
    serve(&server, "/small.zip", zip(5), false).await;
    serve(&server, "/big.zip", vec![b'x'; 9 * 1024 * 1024], false).await;
    let pol = policy(&server);
    let small = Url::parse(&format!("{}/small.zip", server.uri())).unwrap();
    let p = peek(&client(), &pol, &small, None, "zip").await.unwrap();
    assert!(matches!(p, Peek::Archive { total: 5, .. }), "{p:?}");
    let big = Url::parse(&format!("{}/big.zip", server.uri())).unwrap();
    let e = peek(&client(), &pol, &big, None, "zip").await.unwrap_err();
    assert!(matches!(e, PeekError::NoRanges { .. }), "{e:?}");
    assert!(e.to_string().contains("only sends whole files"));
}

#[tokio::test]
async fn unlisted_hosts_are_not_contacted() {
    let server = MockServer::start().await;
    let seen = serve(&server, "/a.csv", b"a,b\n1,2\n".to_vec(), true).await;
    let other = SitePolicy {
        api_hosts: vec![],
        file_hosts: vec![HostRule::parse("example.org")],
        session: SessionMode::None,
    };
    let link = Url::parse(&format!("{}/a.csv", server.uri())).unwrap();
    let e = peek(&client(), &other, &link, None, "csv").await.unwrap_err();
    assert!(e.to_string().contains("doesn't list"), "{e}");
    assert!(seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn files_on_disk_are_read_the_same_way() {
    let dir = tempfile::tempdir().unwrap();
    let z = dir.path().join("report.zip");
    std::fs::write(&z, zip(2000)).unwrap();
    match pelickan_core::preview::peek_file(&z).await.unwrap() {
        Peek::Archive { total, entries, .. } => {
            assert_eq!(total, 2000);
            assert!(!entries.is_empty());
        }
        p => panic!("{p:?}"),
    }
    let c = dir.path().join("bores.csv");
    std::fs::write(&c, "bore,depth\nRN1,12.5\n").unwrap();
    match pelickan_core::preview::peek_file(&c).await.unwrap() {
        Peek::Table { header, rows, more } => {
            assert_eq!(header, ["bore", "depth"]);
            assert_eq!(rows.len(), 1);
            assert!(!more);
        }
        p => panic!("{p:?}"),
    }
}

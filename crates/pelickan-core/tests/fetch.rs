//! File fetch (promoted from prototypes/fetch). Behaviour against local mocks shaped like the portals observed on
//! 13 December 2026: a plain CKAN portal serving files directly
//! (data.gov.au), and a portal whose download link is behind a firewall
//! challenge and redirects to a short-lived signed storage link (GSQ).

use pelickan_core::fetch::*;
use pelickan_core::template::SessionMode;
use url::Url;
use wiremock::matchers::{header, header_exists, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const BODY: &[u8] = b"%PDF-1.6 hello from a mock portal, long enough to split";

fn rule(server: &MockServer, prefix: &str) -> HostRule {
    let u = Url::parse(&server.uri()).unwrap();
    HostRule::parse(&format!(
        "{}:{}{}",
        u.host_str().unwrap(),
        u.port().unwrap(),
        prefix
    ))
}

fn authority(server: &MockServer) -> String {
    server.uri().trim_start_matches("http://").to_string()
}

/// Serves BODY with Range support and an ETag.
struct RangedFile;
impl wiremock::Respond for RangedFile {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let etag = "\"abc123\"";
        if let Some(r) = req.headers.get("range").and_then(|v| v.to_str().ok()) {
            let spec = r.trim_start_matches("bytes=");
            let (a, b) = spec.split_once('-').unwrap();
            let a: usize = a.parse().unwrap();
            if a >= BODY.len() {
                return ResponseTemplate::new(416);
            }
            let b: usize = if b.is_empty() {
                BODY.len() - 1
            } else {
                b.parse::<usize>().unwrap().min(BODY.len() - 1)
            };
            return ResponseTemplate::new(206)
                .insert_header("etag", etag)
                .insert_header("content-range", format!("bytes {a}-{b}/{}", BODY.len()).as_str())
                .set_body_bytes(&BODY[a..=b]);
        }
        ResponseTemplate::new(200)
            .insert_header("etag", etag)
            .set_body_bytes(BODY)
    }
}

#[tokio::test]
async fn plain_portal_serves_file_directly() {
    let portal = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/dataset/x/resource/y/download/data.csv"))
        .respond_with(RangedFile)
        .mount(&portal)
        .await;
    let policy = SitePolicy {
        api_hosts: vec![rule(&portal, "/")],
        file_hosts: vec![],
        session: SessionMode::None,
    };
    let link = Url::parse(&format!(
        "{}/dataset/x/resource/y/download/data.csv",
        portal.uri()
    ))
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("data.csv");

    let d = get(&client(), &policy, &link, None, &dest).await.unwrap();
    assert_eq!(d.bytes, BODY.len() as u64);
    assert_eq!(std::fs::read(&dest).unwrap(), BODY);
}

/// GSQ shape: /download/ challenges without a session, redirects to a
/// signed storage URL with one. The cookie must never reach storage.
async fn gsq_like() -> (MockServer, MockServer, SitePolicy, Url) {
    let portal = MockServer::start().await;
    let storage = MockServer::start().await;
    let signed = format!("{}/bucket/Report/1/doc.pdf?X-Amz-Signature=sig", storage.uri());
    Mock::given(method("GET"))
        .and(path("/download/doc.pdf"))
        .and(header("cookie", "aws-waf-token=ok"))
        .respond_with(ResponseTemplate::new(302).insert_header("location", signed.as_str()))
        .with_priority(1)
        .mount(&portal)
        .await;
    Mock::given(method("GET"))
        .and(path("/download/doc.pdf"))
        .respond_with(ResponseTemplate::new(202).insert_header("x-amzn-waf-action", "challenge"))
        .with_priority(2)
        .mount(&portal)
        .await;
    Mock::given(method("GET"))
        .and(path("/bucket/Report/1/doc.pdf"))
        .respond_with(RangedFile)
        .mount(&storage)
        .await;
    let policy = SitePolicy {
        api_hosts: vec![rule(&portal, "/")],
        file_hosts: vec![rule(&storage, "/bucket/")],
        session: SessionMode::Browser,
    };
    let link = Url::parse(&format!("{}/download/doc.pdf", portal.uri())).unwrap();
    (portal, storage, policy, link)
}

#[tokio::test]
async fn challenge_is_reported_not_passed() {
    let (_p, _s, policy, link) = gsq_like().await;
    let r = resolve(&client(), &policy, &link, None).await.unwrap();
    assert_eq!(
        r,
        Resolution::Challenge {
            kind: ChallengeKind::AwsWaf,
            at: link
        }
    );
}

#[tokio::test]
async fn cleared_session_resolves_and_cookie_stays_on_portal() {
    let (portal, storage, policy, link) = gsq_like().await;
    let session = PortalSession::new(&authority(&portal), "aws-waf-token=ok");
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("doc.pdf");

    let d = get(&client(), &policy, &link, Some(&session), &dest)
        .await
        .unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), BODY);
    assert_eq!(d.etag.as_deref(), Some("\"abc123\""));

    for req in storage.received_requests().await.unwrap() {
        assert!(
            req.headers.get("cookie").is_none(),
            "session cookie leaked to storage host"
        );
        assert!(req
            .headers
            .get("user-agent")
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("Pelickan/"));
    }
}

#[tokio::test]
async fn redirect_to_unlisted_host_is_refused() {
    let (portal, _storage, mut policy, link) = gsq_like().await;
    policy.file_hosts.clear();
    let session = PortalSession::new(&authority(&portal), "aws-waf-token=ok");
    let r = resolve(&client(), &policy, &link, Some(&session)).await.unwrap();
    assert!(matches!(r, Resolution::HostNotAllowed(_)), "{r:?}");
}

#[tokio::test]
async fn storage_refusal_is_unavailable() {
    // GSQ's API `url` field: S3 answers 403 to everyone.
    let storage = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(403))
        .mount(&storage)
        .await;
    let policy = SitePolicy {
        api_hosts: vec![],
        file_hosts: vec![rule(&storage, "/")],
        session: SessionMode::None,
    };
    let link = Url::parse(&format!("{}/Report%2f1%2fdoc.pdf", storage.uri())).unwrap();
    let r = resolve(&client(), &policy, &link, None).await.unwrap();
    assert!(matches!(r, Resolution::Unavailable { status: 403, .. }), "{r:?}");
}

#[tokio::test]
async fn resumes_a_part_file_with_if_range() {
    let storage = MockServer::start().await;
    Mock::given(method("GET"))
        .and(header_exists("if-range"))
        .respond_with(RangedFile)
        .mount(&storage)
        .await;
    let url = Url::parse(&format!("{}/f.pdf", storage.uri())).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("f.pdf");
    std::fs::write(dir.path().join("f.pdf.part"), &BODY[..10]).unwrap();
    std::fs::write(dir.path().join("f.pdf.part.etag"), "\"abc123\"").unwrap();

    let d = download(&client(), &url, &dest).await.unwrap();
    assert_eq!(d.resumed_from, 10);
    assert_eq!(std::fs::read(&dest).unwrap(), BODY);
    assert!(!dir.path().join("f.pdf.part").exists());
}

#[tokio::test]
async fn expired_signed_link_is_re_resolved_once() {
    let (portal, storage, policy, link) = gsq_like().await;
    // First full GET of the signed link is refused (expired); later ones work.
    storage.reset().await;
    Mock::given(method("GET"))
        .and(header("range", "bytes=0-0"))
        .respond_with(RangedFile)
        .with_priority(1)
        .mount(&storage)
        .await;
    Mock::given(method("GET"))
        .and(|r: &Request| r.headers.get("range").is_none())
        .respond_with(ResponseTemplate::new(403))
        .up_to_n_times(1)
        .with_priority(2)
        .mount(&storage)
        .await;
    Mock::given(method("GET"))
        .respond_with(RangedFile)
        .with_priority(5)
        .mount(&storage)
        .await;
    let session = PortalSession::new(&authority(&portal), "aws-waf-token=ok");
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("doc.pdf");

    get(&client(), &policy, &link, Some(&session), &dest)
        .await
        .unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), BODY);
    let portal_hits = portal.received_requests().await.unwrap().len();
    assert_eq!(portal_hits, 2, "portal link resolved twice");
}

fn fast_retry(attempts: u32) -> RetryPolicy {
    RetryPolicy {
        attempts,
        base: std::time::Duration::from_millis(5),
    }
}

#[tokio::test]
async fn transient_503_is_retried_then_succeeds() {
    let portal = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/f.csv"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(2)
        .with_priority(1)
        .mount(&portal)
        .await;
    Mock::given(method("GET"))
        .and(path("/f.csv"))
        .respond_with(RangedFile)
        .with_priority(2)
        .mount(&portal)
        .await;
    let policy = SitePolicy {
        api_hosts: vec![rule(&portal, "/")],
        file_hosts: vec![],
        session: SessionMode::None,
    };
    let link = Url::parse(&format!("{}/f.csv", portal.uri())).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("f.csv");
    let d = get_with_retry(
        &client(),
        &policy,
        &link,
        None,
        &dest,
        &mut |_| {},
        &fast_retry(4),
    )
    .await
    .unwrap();
    assert_eq!(d.bytes, BODY.len() as u64);
}

#[tokio::test]
async fn retries_stop_after_the_limit() {
    let portal = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/f.csv"))
        .respond_with(ResponseTemplate::new(503))
        .expect(3)
        .mount(&portal)
        .await;
    let policy = SitePolicy {
        api_hosts: vec![rule(&portal, "/")],
        file_hosts: vec![],
        session: SessionMode::None,
    };
    let link = Url::parse(&format!("{}/f.csv", portal.uri())).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let r = get_with_retry(
        &client(),
        &policy,
        &link,
        None,
        &dir.path().join("f"),
        &mut |_| {},
        &fast_retry(3),
    )
    .await;
    assert!(matches!(r, Err(FetchError::Status { status: 503, .. })));
}

#[tokio::test]
async fn a_403_is_not_retried() {
    let portal = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/f.csv"))
        .respond_with(ResponseTemplate::new(403))
        .expect(1)
        .mount(&portal)
        .await;
    let policy = SitePolicy {
        api_hosts: vec![rule(&portal, "/")],
        file_hosts: vec![],
        session: SessionMode::None,
    };
    let link = Url::parse(&format!("{}/f.csv", portal.uri())).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let r = get_with_retry(
        &client(),
        &policy,
        &link,
        None,
        &dir.path().join("f"),
        &mut |_| {},
        &fast_retry(3),
    )
    .await;
    assert!(matches!(
        r,
        Err(FetchError::NotResolved(Resolution::Unavailable {
            status: 403,
            ..
        }))
    ));
}

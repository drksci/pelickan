//! Contract tests: the CKAN client and site operations against responses
//! recorded from GSQ and data.gov.au on 13 December 2026 (`fixtures/`),
//! served by a local mock. No live network.

use pelickan_core::ckan::{CkanError, Client};
use pelickan_core::registry;
use pelickan_core::site::{DatasetQuery, Site};
use pelickan_core::Size;
use url::Url;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn fixture(p: &str) -> String {
    std::fs::read_to_string(format!("{}/../../fixtures/{p}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn json(body: String) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .insert_header("content-type", "application/json")
        .set_body_string(body)
}

async fn site(id: &str, server: &MockServer) -> Site {
    let t = registry::bundled(id).unwrap();
    let base = Url::parse(&format!("{}/api/3/action/", server.uri())).unwrap();
    Site::with_client(t, Client::new(base, 2, 0))
}

#[tokio::test]
async fn gsq_collections_come_from_the_report_type_facet() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/3/action/package_search"))
        .and(query_param("q", "type:report"))
        .and(query_param("rows", "0"))
        .and(query_param("facet.field", "[\"georesource_report_type\"]"))
        .respond_with(json(fixture("gsq/package_search_facet.json")))
        .mount(&server)
        .await;
    let s = site("au.qld.gsq-reports", &server).await;
    let cols = s.collections().await.unwrap();
    assert!(cols.len() > 10, "{}", cols.len());
    let wcr = cols
        .iter()
        .find(|c| c.slug == "well-completion-report")
        .expect("well completion");
    assert_eq!(wcr.label, "Well or Bore Completion Report");
    assert_eq!(
        wcr.filter.as_deref(),
        Some("georesource_report_type:\"http://linked.data.gov.au/def/georesource-report/well-completion-report\"")
    );
    assert!(wcr.count.unwrap() > 1000);
    // Sorted by count, biggest first.
    assert!(cols.windows(2).all(|w| w[0].count >= w[1].count));
}

#[tokio::test]
async fn gsq_dataset_page_and_file_link_use_download_url() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/3/action/package_search"))
        .respond_with(json(fixture("gsq/package_search_page.json")))
        .mount(&server)
        .await;
    let s = site("au.qld.gsq-reports", &server).await;
    let page = s
        .datasets(&DatasetQuery {
            rows: Some(2),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(page.count, 107_676);
    let d = &page.results[0];
    assert_eq!(d.name(), "cr169600");
    let r = &d.resources()[0];
    assert_eq!(r.size(s.template.size_field()), Some(Size::Estimate(3_670_016)));
    let link = s.file_link(r).unwrap();
    assert_eq!(link.host_str(), Some("geoscience.data.qld.gov.au"));
    assert!(link.path().contains("/download/"));
    let fields = s.fields(d, false);
    assert!(
        fields
            .iter()
            .any(|(k, v)| k == "Report ID" && v.starts_with("CR")),
        "{fields:?}"
    );
    assert!(fields.iter().any(|(k, _)| k == "Report type"));

    // The collections query is applied to every dataset list.
    let reqs = server.received_requests().await.unwrap();
    let q: Vec<(String, String)> = reqs[0].url.query_pairs().into_owned().collect();
    assert!(q.iter().any(|(k, v)| k == "fq" && v == "(type:report)"), "{q:?}");
    assert!(q
        .iter()
        .any(|(k, v)| k == "sort" && v == "metadata_modified desc"));
}

#[tokio::test]
async fn search_combines_collection_filters_and_text() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/3/action/package_search"))
        .respond_with(json(fixture("gsq/package_search_page.json")))
        .mount(&server)
        .await;
    let s = site("au.qld.gsq-reports", &server).await;
    let col = pelickan_core::Collection {
        label: "x".into(),
        slug: "x".into(),
        value: "v".into(),
        count: None,
        filter: Some("georesource_report_type:\"v\"".into()),
    };
    s.datasets(&DatasetQuery {
        collection: Some(&col),
        text: Some("cameron"),
        filters: vec![("res_format".into(), "PDF".into())],
        since: Some("2024-01-01"),
        page: 2,
        rows: Some(10),
        ..Default::default()
    })
    .await
    .unwrap();
    let reqs = server.received_requests().await.unwrap();
    let q: std::collections::HashMap<String, String> = reqs[0].url.query_pairs().into_owned().collect();
    assert_eq!(q["q"], "cameron");
    assert_eq!(q["start"], "20");
    assert_eq!(q["rows"], "10");
    assert_eq!(q["sort"], "score desc, metadata_modified desc");
    assert_eq!(
        q["fq"],
        "(type:report) AND (georesource_report_type:\"v\") AND (res_format:\"PDF\") AND (metadata_modified:[2024-01-01T00:00:00Z TO *])"
    );
}

#[tokio::test]
async fn data_gov_au_collections_are_organisations() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/3/action/package_search"))
        .and(query_param("facet.field", "[\"organization\"]"))
        .respond_with(json(fixture("data.gov.au/package_search_organizations.json")))
        .mount(&server)
        .await;
    let s = site("au.gov.data", &server).await;
    let cols = s.collections().await.unwrap();
    assert!(cols.len() > 50, "{}", cols.len());
    assert!(cols
        .iter()
        .all(|c| c.filter.as_deref().unwrap().starts_with("organization:\"")));
    assert!(cols.iter().all(|c| !c.label.is_empty() && c.count.unwrap() > 0));
}

#[tokio::test]
async fn html_403_is_reported_as_refusal() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(403)
                .insert_header("content-type", "text/html")
                .set_body_string("<html>no</html>"),
        )
        .mount(&server)
        .await;
    let s = site("au.gov.data", &server).await;
    let e = s.ckan.status_show().await.unwrap_err();
    assert!(matches!(e, CkanError::Refused { status: 403, .. }), "{e:?}");
}

#[tokio::test]
async fn waf_challenge_on_api_is_reported() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(202).insert_header("x-amzn-waf-action", "challenge"))
        .mount(&server)
        .await;
    let s = site("au.gov.data", &server).await;
    let e = s.ckan.status_show().await.unwrap_err();
    assert!(matches!(e, CkanError::Challenge { .. }), "{e:?}");
}

#[tokio::test]
async fn not_found_error_from_ckan() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(404)
                .insert_header("content-type", "application/json")
                .set_body_string(
                    r#"{"success": false, "error": {"__type": "Not Found Error", "message": "Not found"}}"#,
                ),
        )
        .mount(&server)
        .await;
    let s = site("au.gov.data", &server).await;
    let e = s.dataset("nope").await.unwrap_err();
    assert!(matches!(e, CkanError::NotFound(_)), "{e:?}");
}

#[tokio::test]
async fn retries_429_with_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "0"))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(json(fixture("data.gov.au/status_show.json")))
        .with_priority(2)
        .mount(&server)
        .await;
    let s = site("au.gov.data", &server).await;
    let st = s.ckan.status_show().await.unwrap();
    assert_eq!(st["site_title"], "Data.gov.au");
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn every_request_sends_pelickan_user_agent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(json(fixture("gsq/status_show.json")))
        .mount(&server)
        .await;
    let s = site("au.qld.gsq-reports", &server).await;
    s.ckan.status_show().await.unwrap();
    for r in server.received_requests().await.unwrap() {
        let ua = r.headers.get("user-agent").unwrap().to_str().unwrap();
        assert!(
            ua.starts_with("Pelickan/") && ua.contains("github.com/drksci/pelickan"),
            "{ua}"
        );
    }
}

#[tokio::test]
async fn a_watch_records_first_then_reports_new_files() {
    use pelickan_core::watch::{scan, Watch};
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/3/action/package_search"))
        .and(wiremock::matchers::query_param_is_missing("start"))
        .respond_with(json(fixture("gsq/package_search_page.json")))
        .mount(&server)
        .await;
    // Later pages are empty, so a scan ends after one page.
    Mock::given(method("GET"))
        .and(path("/api/3/action/package_search"))
        .respond_with(json(
            r#"{"success":true,"result":{"count":2,"results":[],"facets":{},"search_facets":{}}}"#.into(),
        ))
        .mount(&server)
        .await;
    let s = site("au.qld.gsq-reports", &server).await;
    let data = tempfile::tempdir().unwrap();
    let mut w = Watch::new("au.qld.gsq-reports", "all", None, data.path().join("dl"));
    w.get_new = true;
    let first = scan(data.path(), &s, &mut w).await.unwrap();
    assert!(first.first_scan && first.matches > 0 && first.new_files == 0);
    // Forget one file: the next scan sees it as new and queues it.
    let p = data.path().join("watch-seen-all.json");
    let mut v: Vec<String> = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    v.pop();
    std::fs::write(&p, serde_json::to_string(&v).unwrap()).unwrap();
    let second = scan(data.path(), &s, &mut w).await.unwrap();
    assert_eq!((second.new_files, second.queued), (1, 1));
    assert_eq!(w.new_count, 1);
    let q = pelickan_core::queue::Queue::open(data.path()).unwrap();
    assert_eq!(q.list(None, &[]).unwrap().len(), 1);
}

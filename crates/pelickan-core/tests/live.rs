//! Live checks against real portals. Ignored by default so CI makes no
//! network calls; run with `cargo test -p pelickan-core --test live -- --ignored`.
//! Gentle: a handful of requests per run.

use pelickan_core::fetch::{self, SitePolicy};
use pelickan_core::paths;
use pelickan_core::registry;
use pelickan_core::site::{DatasetQuery, Site};

#[tokio::test]
#[ignore]
async fn data_gov_au_template_lists_shows_and_downloads() {
    let s = Site::new(registry::bundled("au.gov.data").unwrap());
    let cols = s.collections().await.unwrap();
    assert!(cols.len() > 50, "organisations: {}", cols.len());
    let page = s
        .datasets(&DatasetQuery {
            text: Some("native title determination applications"),
            rows: Some(5),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(page.count > 0);
    let d = s.dataset(page.results[0].name()).await.unwrap();
    // A small file on a listed host.
    let policy = SitePolicy::from_template(&s.template, &[]);
    let small = d
        .resources()
        .into_iter()
        .find(|r| {
            r.size("size").is_some_and(|z| z.bytes() < 200_000)
                && s.file_link(r).is_some_and(|u| policy.allows(&u))
        })
        .expect("a small file on data.gov.au");
    let dir = tempfile::tempdir().unwrap();
    let dest = paths::layout_path(&s.template, dir.path(), "live", &d, &small).unwrap();
    let got = fetch::get(
        &fetch::client(),
        &policy,
        &s.file_link(&small).unwrap(),
        None,
        &dest,
    )
    .await
    .unwrap();
    assert_eq!(got.bytes, std::fs::metadata(&dest).unwrap().len());
    assert!(got.bytes > 0);
}

#[tokio::test]
#[ignore]
async fn bare_url_probe_finds_data_gov_au_api_path() {
    let t = pelickan_core::probe::probe("data.gov.au").await.unwrap();
    assert_eq!(t.api_path(), "/data/api/3/action/");
    assert_eq!(t.id, "au.gov.data");
    let s = Site::new(t);
    assert!(!s.collections().await.unwrap().is_empty());
}

#[tokio::test]
#[ignore]
async fn gsq_template_lists_report_types_and_reports() {
    let s = Site::new(registry::bundled("au.qld.gsq-reports").unwrap());
    let cols = s.collections().await.unwrap();
    let wcr = cols.iter().find(|c| c.slug == "well-completion-report").unwrap();
    let page = s
        .datasets(&DatasetQuery {
            collection: Some(wcr),
            rows: Some(3),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(page.count > 1000);
    assert!(s.file_link(&page.results[0].resources()[0]).is_some());
}

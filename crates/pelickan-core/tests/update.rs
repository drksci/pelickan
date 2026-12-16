//! The desktop update check against a mock of GitHub's release API.

use pelickan_core::update::{check_at, DOWNLOAD_BASE};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn api(body: serde_json::Value) -> (MockServer, String) {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/releases/latest"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let url = format!("{}/releases/latest", server.uri());
    (server, url)
}

#[tokio::test]
async fn offers_a_newer_release_once_its_installer_is_up() {
    let c = pelickan_core::fetch::client();
    let (_s, url) = api(json!({"tag_name": "v0.3.2", "assets": [{"name": "Pelickan-mac.dmg"}]})).await;
    let u = check_at(&c, &url, "0.3.1", "Pelickan-mac.dmg")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(u.version, "0.3.2");
    assert_eq!(u.url, format!("{DOWNLOAD_BASE}Pelickan-mac.dmg"));
    // Same version: nothing to offer.
    assert_eq!(
        check_at(&c, &url, "0.3.2", "Pelickan-mac.dmg").await.unwrap(),
        None
    );
    // Installer for this system not built yet: wait.
    assert_eq!(
        check_at(&c, &url, "0.3.1", "Pelickan-windows-setup.exe")
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn ignores_prereleases_and_reports_errors() {
    let c = pelickan_core::fetch::client();
    let (_s, url) =
        api(json!({"tag_name": "v9.0.0", "prerelease": true, "assets": [{"name": "Pelickan-mac.dmg"}]}))
            .await;
    assert_eq!(
        check_at(&c, &url, "0.3.1", "Pelickan-mac.dmg").await.unwrap(),
        None
    );
    let server = MockServer::start().await;
    let err = check_at(&c, &format!("{}/nope", server.uri()), "0.3.1", "Pelickan-mac.dmg").await;
    assert!(err.is_err());
}

//! `pelickan-fetch-prototype <link> <dest> [options]`
//!
//! Try the generic fetch against a real portal from your own machine.
//!
//!   --api-host <rule>     portal host (default: the link's host)
//!   --file-host <rule>    extra allowed file location, `host[/prefix/]`; repeatable
//!   --session-stdin       read a Cookie header for the portal host from stdin,
//!                         copied from a browser where you cleared the portal's check
//!   --resolve-only        print where the link resolves and stop
//!
//! Example (GSQ report PDF via its portal download link):
//!
//!   pelickan-fetch-prototype \
//!     'https://geoscience.data.qld.gov.au/data/dataset/<pkg>/resource/<res>/download/<key>' \
//!     report.pdf \
//!     --file-host s3.ap-southeast-2.amazonaws.com/gsq-prod-ckan-horizon-public/

use std::path::PathBuf;

use pelickan_fetch_prototype::*;
use tokio::io::AsyncReadExt;
use url::Url;

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let mut positional = Vec::new();
    let mut api_hosts = Vec::new();
    let mut file_hosts = Vec::new();
    let mut session_stdin = false;
    let mut resolve_only = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--api-host" => {
                api_hosts.push(HostRule::parse(&args.next().expect("--api-host value")))
            }
            "--file-host" => {
                file_hosts.push(HostRule::parse(&args.next().expect("--file-host value")))
            }
            "--session-stdin" => session_stdin = true,
            "--resolve-only" => resolve_only = true,
            _ => positional.push(a),
        }
    }
    if positional.is_empty() || (!resolve_only && positional.len() < 2) {
        eprintln!("usage: pelickan-fetch-prototype <link> <dest> [--file-host host/prefix/]... [--session-stdin] [--resolve-only]");
        std::process::exit(2);
    }
    let link = Url::parse(&positional[0]).expect("link is a URL");
    let portal = link.host_str().expect("link has a host").to_string();
    if api_hosts.is_empty() {
        api_hosts.push(HostRule::parse(&portal));
    }
    let session = if session_stdin {
        let mut s = String::new();
        tokio::io::stdin()
            .read_to_string(&mut s)
            .await
            .expect("read stdin");
        Some(PortalSession::new(
            &portal,
            s.trim().trim_start_matches("Cookie:").trim(),
        ))
    } else {
        None
    };
    let policy = SitePolicy {
        api_hosts,
        file_hosts,
        session: if session.is_some() {
            SessionMode::Browser
        } else {
            SessionMode::None
        },
    };
    let client = client();

    if resolve_only {
        match resolve(&client, &policy, &link, session.as_ref()).await {
            Ok(Resolution::Ready(u)) => println!(
                "ready: {}://{}{} (query hidden)",
                u.scheme(),
                u.host_str().unwrap_or(""),
                u.path()
            ),
            Ok(r) => println!("{r:?}"),
            Err(e) => {
                eprintln!("error: {e}");
                std::process::exit(3);
            }
        }
        return;
    }

    let dest = PathBuf::from(&positional[1]);
    match get(&client, &policy, &link, session.as_ref(), &dest).await {
        Ok(d) => println!(
            "saved {} ({} bytes, etag {:?}, resumed from {})",
            dest.display(),
            d.bytes,
            d.etag,
            d.resumed_from
        ),
        Err(FetchError::NotResolved(Resolution::Challenge { kind, at })) => {
            eprintln!(
                "{kind:?} check at {at}. Clear it in a browser, then rerun with --session-stdin."
            );
            std::process::exit(3);
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(3);
        }
    }
}

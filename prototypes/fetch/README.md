# Fetch prototype

> Promoted on 13 December 2026: this code now lives in `crates/pelickan-core/src/fetch.rs`, with its tests in `crates/pelickan-core/tests/fetch.rs`. The prototype is kept as the record of the live runs below.

Throwaway prototype of Pelickan's generic file fetch, described in [Architecture: File fetch](../../docs/architecture.md#file-fetch). Not part of the workspace; the download worker in `pelickan-core` should start from it and then this folder can go.

What it does, for any CKAN portal:

1. Resolves a file link hop by hop with Pelickan's own user agent, checking each hop against allowed host rules (`host[:port][/path/prefix/]`).
2. Stops with a challenge result on `x-amzn-waf-action: challenge|captcha` or `cf-mitigated: challenge`. It never tries to answer one.
3. Sends a portal session (a `Cookie` header the person got by clearing the check themselves) only to the portal host, never to file hosts.
4. Downloads the resolved URL with no cookies to `.part`, resumes with `Range` + `If-Range`, checks the total length, and re-resolves once if a signed link expires.

## Tests

```
cargo test
```

Seven tests against local mocks shaped like a plain portal (data.gov.au) and like GSQ (challenge on `/download/`, redirect to a signed storage link, 403 on the raw S3 `url`): direct download, challenge reported, cookie kept off the storage host, unlisted redirect refused, refusal reported, resume, and re-resolve after expiry.

## Live results, 13 December 2026

Run from a cloud environment (a datacentre address) with the prototype's own user agent, after the seven mock tests passed there too.

| Test | Result |
|---|---|
| data.gov.au small upload (`bridges.geojson`, 82 KB) | Saved on the first hop, ETag recorded |
| data.gov.au 64 MB zip, stopped after 3 s, then rerun | Rerun resumed from 902,032 bytes, final 63,899,163 bytes matched `Content-Length`, `unzip -t` clean |
| Same zip with a 1 MB `.part` and a stale ETag | Server ignored the range (`If-Range` mismatch, 200), prototype restarted from 0, file identical to the first |
| data.gov.au `Range: bytes=100-199` | 206, 100 bytes; with a wrong `If-Range`, 200 |
| GSQ API `status_show`, `resource_show` | 200 |
| GSQ resource `url` (raw S3) | 403 |
| GSQ report `download_url` (two reports) | 202, empty body, `x-amzn-waf-action: challenge`. Prototype reported `Challenge { kind: AwsWaf }` and stopped, as designed |

So data.gov.au works end to end with no session, and GSQ's `/download/` hop challenges a plain non-browser client from a datacentre address. Nothing was tried to get past the check.

### From a home connection, the same evening

Run on a desktop Mac on a residential connection (Vodafone Australia), same code, same user agent, no cookies. The seven mock tests passed there first.

| Test | Result |
|---|---|
| GSQ report `download_url`, `--resolve-only` (two reports) | `ready`: one hop to `s3.ap-southeast-2.amazonaws.com/gsq-prod-ckan-horizon-public/…`, no challenge |
| Same two links, full download | Saved, 3,667,519 and 4,635,428 bytes, both valid PDFs, ETags recorded |
| One `download_url` each from map-collection, magnetic, dataset (`curl` with the prototype's user agent) | 302 to the public bucket, no `x-amzn-waf-action` |

So GSQ's challenge depends on the address, not the client. From home the prototype downloads GSQ files with no session. The session test below was not run, because nothing challenged; it still needs a challenged address (a datacentre or VPN) and a person.

## Trying it on GSQ

From a machine that can reach GSQ:

```
cargo run -- '<a report resource download_url>' report.pdf \
  --file-host s3.ap-southeast-2.amazonaws.com/gsq-prod-ckan-horizon-public/ --resolve-only
```

Expect a challenge result. Then open the same link in your own browser, let GSQ's check pass, copy the request's `Cookie` header for `geoscience.data.qld.gov.au` from the browser's developer tools, and pipe it in:

```
pbpaste | cargo run -- '<download_url>' report.pdf \
  --file-host s3.ap-southeast-2.amazonaws.com/gsq-prod-ckan-horizon-public/ --session-stdin
```

If that saves the file, cookie reuse works for GSQ. If it still reports a challenge, GSQ needs link capture in the visible window instead. Record the result in [gsq.md](../../docs/gsq.md#access).

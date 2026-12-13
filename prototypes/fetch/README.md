# Fetch prototype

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

# Spec: releases, stored queue, bulk series

Status: agreed direction, 13 December 2026. Three small PRs, in this order.

## Why

The lead user story: a researcher wants every Queensland Government Mining Journal and every Department of Mines annual report (under 200 files) on disk, resumable, and later searchable. Today `pelickan get` handles one dataset at a time, and a stopped run loses its queue. Nobody can try the app without installing Rust.

## A. Releases (cargo-dist)

- Tagged `v*` builds binaries for Linux (x86_64, aarch64), macOS (x86_64, aarch64) and Windows (x86_64), with a shell installer, a PowerShell installer, and checksums, attached to a GitHub Release.
- Homebrew formula in a `drksci/homebrew-tap` repository. That needs a new repository and a token secret, so it is switched on only when the owner creates them.
- README and `docs/cli.md` show the install lines.
- Done when: `dist plan` passes in CI and the generated release workflow is committed. No tag is pushed without the owner.

## B. Stored queue (SQLite)

- One database file `pelickan.db` in the data folder, `rusqlite` with the bundled feature.
- Table `jobs`: id, site id, dataset name, resource id, label, resolved link, destination path, expected size, state (`queued`, `running`, `done`, `failed`, `needs_person`, `blocked_host`), bytes written, error, timestamps.
- `get` writes jobs first, then runs them. A killed run leaves unfinished jobs `queued`. Re-running the same command skips `done` jobs and resumes the rest. `pelickan queue` lists, `queue run` resumes, `queue clear` removes finished jobs.
- The TUI downloads overlay should read the same table so a restart shows the queue. That is a follow-up after the CLI half; the first PR covers the core table and the CLI commands only.
- `sites.json` and `sessions/` stay as they are. No search cache yet (FTS5 comes with text search, later).
- Done when: kill a run midway, rerun, and it finishes without refetching completed files; tests cover state transitions.

## C. Bulk series

- `pelickan get --all-matches` on `search`, or on a collection, queues every file of every match: `pelickan get --site gsq --collection annual-reports --query "Department of Mines" --all`.
- Always shows a plan first (datasets, files, estimated size, new hosts) and asks, unless `--yes`. Dry run is `--dry-run`.
- Pages through results with the template's page size and the same pacing and concurrency limits as any get. Resumable through B.
- TUI: `G` on the dataset list queues every match of the current search, behind the same plan screen.
- Done when: a series of more than one page of results queues, a stopped run resumes, and the plan numbers match what lands on disk (checked on data.gov.au; GSQ from a home address).

# History

Where Pelickan came from, so that earlier code is not mistaken for the current plan.

## Earlier projects

| Project | What it was | Status |
|---|---|---|
| `gsq-sync` | A Python tool for syncing GSQ data (April 2026) | Superseded by Pelickan. Left as is |
| `geobambi` | A TypeScript GSQ explorer app (May 2026), a rewrite of the same idea | Deprecated on 13 December 2026. Left as is; no fixes planned |

Both called the unversioned `/api/action/` path. GSQ's load balancer refuses that path to non-browser clients, so they sent a browser user agent to get through. Pelickan instead uses the documented `/api/3/action/` path, which answers any client, and sends its own name ([Decisions](decisions.md#honest-user-agent-and-the-documented-api-path), [GSQ portal reference](gsq.md#access)).

Neither project's code is reused: Pelickan's core is Rust. What carried over is knowledge of GSQ's shape (report-type collections, files on S3), which is now written down in the [GSQ portal reference](gsq.md).

## Design timeline

All on 13 December 2026.

1. Found `gsq-sync` and `geobambi`; identified the wrong API path as the reason for the browser user agent.
2. Redesigned as a general CKAN explorer with site templates, first under the working name "Fossick", then named **Pelickan**.
3. Created `drksci/pelickan` with design docs and an MIT licence; squashed history and made it public.
4. Revised the stack from a desktop-only plan (Electrobun was considered) to a Rust core with Tauri 2 for Android, iOS, Windows, macOS and Linux, and a Ratatui terminal executable.
5. Added optional AI assistance (Ask) with OpenRouter sign-in, API keys and local models.
6. Inspected GSQ's live API: confirmed fields, schema labels and counts; found that file downloads were blocked to non-browser clients on that day ([GSQ portal reference](gsq.md)).

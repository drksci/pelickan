//! Pelickan core: site templates, the CKAN client and generic file fetch.
//!
//! No UI and no Tauri. The terminal executable (the `pelickan` package) and the
//! Tauri app call into this library. Design: `docs/architecture.md`.

pub mod ckan;
pub mod crash;
pub mod feedback;
pub mod fetch;
pub mod filter;
pub mod library;
pub mod ops;
pub mod paths;
pub mod pattern;
pub mod preview;
pub mod probe;
pub mod provenance;
pub mod queue;
pub mod registry;
pub mod reqlog;
pub mod runner;
pub mod site;
pub mod space;
pub mod stats;
pub mod store;
pub mod template;
pub mod update;
pub mod watch;

/// Pelickan's own user agent, sent on every request. No impersonation.
pub const USER_AGENT: &str = concat!(
    "Pelickan/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/drksci/pelickan)"
);

pub use ckan::{CkanError, Dataset, Resource, Size};
pub use site::{Collection, DatasetQuery, Site};
pub use template::Template;

//! Pelickan core: site templates, the CKAN client and generic file fetch.
//!
//! No UI and no Tauri. The terminal executable (the `pelickan` package) and the
//! Tauri app call into this library. Design: `docs/architecture.md`.

pub mod ckan;
pub mod crash;
pub mod feedback;
pub mod fetch;
pub mod filter;
pub mod paths;
pub mod ops;
pub mod pattern;
pub mod probe;
pub mod queue;
pub mod runner;
pub mod registry;
pub mod site;
pub mod store;
pub mod template;

/// Pelickan's own user agent, sent on every request. No impersonation.
pub const USER_AGENT: &str = concat!(
    "Pelickan/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/drksci/pelickan)"
);

pub use ckan::{CkanError, Dataset, Resource, Size};
pub use site::{Collection, DatasetQuery, Site};
pub use template::Template;

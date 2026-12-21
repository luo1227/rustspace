//! Stable API for existing RustSpace consumers and the desktop shell.
pub use rustspace_cleanup::{clean, execute};
pub use rustspace_cli::command;
pub use rustspace_domain::{i18n, model, tf};
pub use rustspace_inventory::{files, scan};

pub mod global {
    pub use rustspace_cleanup::global::{clean_cache, lock, remove_target, uninstall};
    pub use rustspace_domain::CACHES;
    pub use rustspace_inventory::global::inspect;
}

#[cfg(test)]
mod tests;

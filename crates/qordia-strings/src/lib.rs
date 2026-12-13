//! Strings for people, in the locales the desk has. A module ships its own strings, in English at
//! least; a theme's strings and the desk's string packages add to them or replace them, and give
//! the text of module manifests in other locales. Each string is under its key, such as
//! `qordia.dock.apps`, and comes from the first locale of a chain that has it, such as `fr-CA`,
//! `fr`, `en`.
//!
//! Pure: packages are read through the theme's [`ThemeSource`](qordia_theme::ThemeSource) port,
//! as they hold only data, as a theme does.
#![forbid(unsafe_code)]

mod catalog;
mod fill;
mod locale;
mod package;
mod strings;

pub use catalog::{Entries, Field, catalog};
pub use fill::fill;
pub use locale::Locale;
pub use package::{Catalogs, MANIFEST_FILE, StringsError, StringsPackage, catalogs_in, load};
pub use qordia_types::catalog_v1::{Message, Plural};
pub use strings::Strings;

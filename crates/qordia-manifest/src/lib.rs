//! The platform manifest (`qordia.json`). [`parse`] turns its text into a checked
//! [`Manifest`]: typed ids, resolved locations and validated sizes, or every problem found,
//! each with its JSON path and a fix.
//!
//! Domain crate: pure Rust with no I/O. The caller reads the file or fetches the URL and
//! passes the text with the location it came from.
#![forbid(unsafe_code)]

mod agents;
mod apps;
mod arguments;
mod auth;
mod categories;
mod check;
mod decode;
mod desk_id;
mod endpoints;
mod entry;
mod error;
mod hotkey;
mod image;
mod integrity;
mod intents;
mod listing;
mod location;
mod model;
mod modules;
mod native;
mod package;
mod place;
mod placeholders;
mod program;
mod route;
mod source;
mod state;
mod strings;
mod team;
mod theme;
mod window;

use qordia_types::manifest_v1 as record;
use qordia_workspace::PlatformId;
use serde::Deserialize;
use url::Url;

pub use agents::{check_unmarked, intent_tool, is_tool_name, is_unseen};
pub use apps::for_modules_only;
pub use arguments::{ArgumentsError, join_arguments, split_arguments};
pub use categories::Category;
pub use check::{
    is_exact_version, is_identifier, is_module_id, is_platform_id, key_path, not_blank, short_name,
    within,
};
pub use decode::{decode, utf8_text};
pub use desk_id::is_desk_id;
pub use endpoints::{Endpoint, EndpointAuth, endpoint_tool, is_model_name};
pub use entry::{ModuleEntry, ModuleSource};
pub use error::{Issue, Issues, ManifestError};
pub use hotkey::{Hotkey, hotkey_keys};
pub use image::{image, image_type};
pub use integrity::Integrity;
pub use intents::{check_contexts, check_intents};
pub use location::{Base, NetworkRefusal, check_network, is_loadable};
pub use model::{
    App, Auth, Listing, Manifest, Platform, RemoteState, Roles, State, Workspace, WorkspaceId,
    WorkspaceKind,
};
pub use modules::{FIRST_PARTY, INSPECTOR, ships_with_runtime};
pub use native::{Native, Takes};
pub use package::package_file;
pub use place::{
    has_user, hides_separator, inside, is_file_here, is_plain_name, is_plain_path, is_this_computer,
};
pub use placeholders::{Template, Unfilled, ValueRefusal};
pub use program::{NativePath, ProgramRefusal, WindowsFolder, check_program};
pub use qordia_types::manifest_v1::{
    DeskWindows, EndpointKind, KeyHeader, LocalMode, ModeChoice, Permission,
};
pub use route::RouteRefusal;
pub use source::AppSource;
pub use team::{DeskTeam, TeamDefaults, TeamFile, parse_team};
pub use theme::DeskTheme;
pub use window::window_size;

/// The name of a desk's manifest in its folder.
pub const MANIFEST_FILE: &str = "qordia.json";

/// Parses and checks a manifest that was loaded from `location`, a `file:` URL or a network
/// URL. `bytes` is UTF-8, with or without a byte-order mark. Relative paths and URLs in it
/// resolve against `location`.
///
/// # Errors
///
/// [`ManifestError`] listing what is wrong: too large, not UTF-8, invalid JSON, a field that
/// does not match the schema, or a value that fails a check (such as a duplicate `appId`,
/// plain http to a remote host, or a bundle outside the manifest's folder).
pub fn parse(bytes: &[u8], location: &Url) -> Result<Manifest, ManifestError> {
    let base = location::Base::new(location)?;
    let record = decode::decode(bytes, decode::SCHEMA)?;
    check::check(&record, &base, bytes)
}

/// The desk's id and its `auth` section in a manifest, checked as [`parse`] checks them, for a
/// service that need not have it from where the desk opens it. The rest of it may resolve only from
/// there, so nothing else is checked.
///
/// # Errors
///
/// As [`parse`], for what is wrong with those two.
pub fn parse_auth(bytes: &[u8]) -> Result<(PlatformId, Option<Auth>), ManifestError> {
    #[derive(Deserialize)]
    struct Signing {
        platform: record::Platform,
        auth: Option<record::Auth>,
    }
    let Signing { platform, auth } = decode::decode(bytes, decode::SCHEMA)?;
    let mut issues = Issues::default();
    let id = check::platform_id(&platform.id, &mut issues);
    let scopes = auth::desk_scopes(auth.as_ref(), &mut issues);
    let auth = auth.and_then(|auth| auth::check(&auth, scopes, &mut issues));
    issues.finish(id.map(|id| (id, auth)))
}

/// The JSON of a manifest, read as [`parse`] reads it, but not checked.
///
/// # Errors
///
/// [`Issue`] when it is too large, not UTF-8, or not JSON.
pub fn json(bytes: &[u8]) -> Result<serde_json::Value, Issue> {
    decode::decode(bytes, decode::SCHEMA)
}

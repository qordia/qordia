//! The desk's own text, which the host shows.

use qordia_types::CommandInfo;

/// What the desk's tray and About page say, in the user's locale.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeskText {
    /// The locale it is in, such as `fr`.
    pub lang: String,
    /// The tray's tooltip: the desk's name, and whether machine policy leaves the computer
    /// unmanaged.
    pub tooltip: String,
    /// The modules' commands, which the tray lists first.
    pub commands: Vec<CommandInfo>,
    /// The tray's item that collects diagnostics.
    pub collect_diagnostics: String,
    /// The About page's title and the tray's item that opens it, when the desk has a theme.
    pub about: Option<String>,
    /// The tray's item that signs the user out, on a desk users sign in to.
    pub sign_out: Option<String>,
    /// The tray's item that ends the desk.
    pub quit: String,
    /// The About page's labels of the desk, the runtime and the theme.
    pub about_labels: [String; 3],
}

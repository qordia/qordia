//! Text for people in the user's locale: the runtime's own, in its tray, About page and system
//! notifications, and what module manifests give, as the runtime tells pages of it.

use qordia_core::lock;
use qordia_modules::{DESK_ID, Loaded};
use qordia_strings::{Field, Locale, Strings, fill};
use qordia_types::StringsInfo;
use qordia_types::module_manifest_v1::Setting;
use qordia_windows::DeskText;
use serde_json::Value;

use super::Runtime;
use super::locales::strings_info;

/// A text's name in the desk's strings, under `qordia.desk.`, and its English.
pub(super) type Phrase = (&'static str, &'static str);

/// Text the runtime shows itself. The desk's strings give each under `qordia.desk.` and its name,
/// such as `qordia.desk.quit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnText {
    /// The tray's item that collects diagnostics.
    CollectDiagnostics,
    /// The About page's title and the tray's item that opens it, with `{product}`.
    About,
    /// The tray's item that signs the user out.
    SignOut,
    /// The tray's item that ends the desk.
    Quit,
    /// The tray's tooltip on a computer that machine policy does not manage, with `{desk}`.
    Unmanaged,
    /// The About page's label of the desk's name.
    AboutDesk,
    /// The About page's label of the runtime's version.
    AboutRuntime,
    /// The About page's label of the theme.
    AboutTheme,
    /// The About page's link to the licences of what the runtime holds.
    AboutNotices,
    /// A system notification's title while the user is signed in, with `{app}` and `{title}`.
    Notified,
    /// A system notification's text while nobody is signed in.
    NewNotification,
    /// What the system tells the user of a command of the tray that did not run, with `{error}`.
    DidNotRun,
    /// Where the diagnostics the user asked for are, with `{file}`.
    DiagnosticsAt,
    /// What the user pastes where a copy that stays in the desk may not go, with `{desk}`.
    CopyStays,
    /// What happened to an app that failed too often, or to a module, with `{app}`.
    Stopped,
    /// Why an app that failed too often is not there.
    StoppedWhy,
    /// The link that loads an app that failed too often again.
    LoadAgain,
    /// When a module that failed too often comes back.
    ModuleStopped,
    /// What the user is asked about an app that does not answer, with `{app}`.
    Hung,
    /// What the answers to it do.
    HungWhy,
    /// The answer that loads the app again.
    Reload,
    /// The answer that leaves the app be.
    Wait,
    /// What the user is told of a desk that opened though its server did not answer.
    Offline,
    /// What that means.
    OfflineWhy,
    /// What the user is told of a desk that started again by itself.
    Restarted,
    /// Why, and what is left of their windows.
    RestartedWhy,
}

impl OwnText {
    /// Its name in the desk's strings, and its English.
    const fn parts(self) -> Phrase {
        match self {
            Self::CollectDiagnostics => ("collectDiagnostics", "Collect diagnostics"),
            Self::About => ("about", "About {product}"),
            Self::SignOut => ("signOut", "Sign out"),
            Self::Quit => ("quit", "Quit"),
            Self::Unmanaged => ("unmanaged", "{desk} (unmanaged)"),
            Self::AboutDesk => ("aboutDesk", "Desk"),
            Self::AboutRuntime => ("aboutRuntime", "Runtime"),
            Self::AboutTheme => ("aboutTheme", "Theme"),
            Self::AboutNotices => ("aboutNotices", "Third-party notices"),
            Self::Notified => ("notified", "{app}: {title}"),
            Self::NewNotification => ("newNotification", "New notification"),
            Self::DidNotRun => ("didNotRun", "It did not run: {error}"),
            Self::CopyStays => (
                "copyStays",
                "What you copied in {desk} cannot be pasted here.",
            ),
            Self::DiagnosticsAt => (
                "diagnosticsAt",
                "Diagnostics are in {file}. They name you and this computer, and hold no token, \
                 context or document.",
            ),
            Self::Stopped => ("stopped", "{app} stopped working"),
            Self::StoppedWhy => (
                "stoppedWhy",
                "It failed several times, so the desk no longer loads it by itself.",
            ),
            Self::LoadAgain => ("loadAgain", "Load it again"),
            Self::ModuleStopped => (
                "moduleStopped",
                "It failed several times. It comes back when you start the desk again.",
            ),
            Self::Hung => ("hung", "{app} is not responding"),
            Self::HungWhy => (
                "hungWhy",
                "You can wait for it, or load it again and lose what you have not saved in it.",
            ),
            Self::Reload => ("reload", "Load again"),
            Self::Wait => ("wait", "Wait"),
            Self::Offline => ("offline", "The desk opened without its server"),
            Self::OfflineWhy => (
                "offlineWhy",
                "The server does not answer, so the desk is as it was when it last did.",
            ),
            Self::Restarted => ("restarted", "The desk started again"),
            Self::RestartedWhy => (
                "restartedWhy",
                "It had stopped working. Your windows are as the desk last saved them.",
            ),
        }
    }

    /// It in English, with each `{name}` of `values` filled, for before any desk has strings.
    #[must_use]
    pub fn in_english(self, values: &[(&str, &str)]) -> String {
        fill(self.parts().1, values)
    }
}

/// The desk's strings in the user's locale, as the runtime looks up what it shows.
pub(super) struct Texts<'a> {
    strings: &'a Strings,
    chain: Vec<Locale>,
}

impl Texts<'_> {
    /// The text of `field` of `id`, a module or something it adds, if the desk's strings have it.
    fn field(&self, id: &str, field: Field) -> Option<String> {
        let text = self.strings.field(id, field, &self.chain);
        text.map(str::to_owned)
    }

    /// The title of `id`, a module or something it adds, whose manifest titles it `english`.
    pub(super) fn title(&self, id: &str, english: &str) -> String {
        let title = self.field(id, Field::Title);
        title.unwrap_or_else(|| english.to_owned())
    }

    /// The title of the module `loaded`.
    pub(super) fn module_title(&self, loaded: &Loaded) -> String {
        let module = &loaded.module;
        self.title(module.id.as_str(), &module.title)
    }

    /// `setting`, whose id is `id`, with its title and description in the user's locale, which
    /// the desk's strings may give where its manifest gives none.
    pub(super) fn setting(&self, id: &str, setting: &Setting) -> Setting {
        let title = self.field(id, Field::Title);
        let description = self.field(id, Field::Description);
        Setting {
            title: title.or_else(|| setting.title.clone()),
            description: description.or_else(|| setting.description.clone()),
            ..setting.clone()
        }
    }

    /// What a settings page shows for each value of `setting`, whose id is `id`: the label the
    /// desk's strings give it, else the value.
    pub(super) fn labels(&self, id: &str, setting: &Setting) -> Vec<String> {
        let label = |value: &Value| {
            let shown = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            let label = self.strings.label(id, &shown, &self.chain);
            label.map_or(shown, str::to_owned)
        };
        setting.enum_.iter().map(label).collect()
    }

    /// `text`, with each `{name}` of `values` filled.
    pub(super) fn own(&self, text: OwnText, values: &[(&str, &str)]) -> String {
        self.phrase(text.parts(), values)
    }

    /// The phrase, with each `{name}` of `values` filled. None may be blank, so where the desk's own
    /// is, it is in English.
    pub(super) fn phrase(&self, (name, english): Phrase, values: &[(&str, &str)]) -> String {
        let own = self.strings.string(DESK_ID, name, &self.chain);
        let own = own.filter(|own| !own.trim().is_empty());
        fill(own.unwrap_or(english), values)
    }
}

impl Runtime {
    /// The runtime on a computer machine policy leaves `unmanaged`, which the tray says.
    #[must_use]
    pub const fn with_unmanaged(mut self, unmanaged: bool) -> Self {
        self.unmanaged = unmanaged;
        self
    }

    /// The desk's strings in the user's locale now.
    pub(super) fn texts(&self) -> Texts<'_> {
        Texts {
            strings: &self.strings,
            chain: self.locale_chain(),
        }
    }

    /// `text` in the user's locale, with each `{name}` of `values` filled, such as
    /// `own_text(OwnText::DiagnosticsAt, &[("file", "diagnostics.zip")])`.
    #[must_use]
    pub fn own_text(&self, text: OwnText, values: &[(&str, &str)]) -> String {
        self.texts().own(text, values)
    }

    /// The runtime's own strings for its pages, such as the sign-in page: the locales of the
    /// chain, and the strings the desk gives under `qordia.desk.` for them, by name.
    pub(super) fn own_strings(&self) -> StringsInfo {
        strings_info(&self.strings, &self.locale_chain(), Some(DESK_ID))
    }

    /// Shows the desk's tray, About page and module windows' titles in the user's locale, as
    /// the desk starts and when that or what the desk has for its user changes.
    pub(super) fn retext(&self) {
        let texts = self.texts();
        let text = self.desk_text(&texts);
        let now = (texts.chain.clone(), text.clone());
        let (chain, shown) = lock(&self.texted).replace(now).unzip();
        if shown.as_ref() != Some(&text) {
            self.ports.host.set_text(text);
        }
        if chain.as_ref() == Some(&texts.chain) {
            return;
        }
        for instance in self.module_instances(|_| true) {
            let Some(loaded) = self.module_of(&instance) else {
                continue;
            };
            let retitled = self
                .ports
                .host
                .retitle(&instance, &texts.module_title(loaded));
            if let Err(error) = retitled {
                tracing::warn!(%instance, %error, "cannot retitle a module's window");
            }
        }
    }

    /// The locale of the runtime's own strings in `texts`, which its pages are in.
    pub(super) fn own_lang(&self, texts: &Texts<'_>) -> String {
        let given = self.strings.of_module(DESK_ID, &texts.chain);
        let mut chain = texts.chain.iter().map(ToString::to_string);
        let lang = chain.find(|locale| given.contains_key(locale));
        lang.unwrap_or_else(|| Locale::fallback().to_string())
    }

    /// What the desk's tray and About page say in `texts`.
    fn desk_text(&self, texts: &Texts<'_>) -> DeskText {
        let own = |text| texts.own(text, &[]);
        let desk = self.manifest.platform().name.as_str();
        let product = self.theme.as_ref().map(|theme| theme.package().product());
        DeskText {
            lang: self.own_lang(texts),
            tooltip: if self.unmanaged {
                texts.own(OwnText::Unmanaged, &[("desk", desk)])
            } else {
                desk.to_owned()
            },
            commands: self.tray_commands(texts),
            agents: self.agents_text(texts),
            collect_diagnostics: own(OwnText::CollectDiagnostics),
            about: product.map(|product| texts.own(OwnText::About, &[("product", product)])),
            sign_out: self.manifest.auth().map(|_| own(OwnText::SignOut)),
            quit: own(OwnText::Quit),
            about_labels: [
                own(OwnText::AboutDesk),
                own(OwnText::AboutRuntime),
                own(OwnText::AboutTheme),
            ],
            about_notices: own(OwnText::AboutNotices),
        }
    }
}

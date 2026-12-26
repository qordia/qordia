//! What module manifests say, and the runtime's own text, in the user's locale.

use std::sync::Arc;

use qordia_permissions::Command;
use qordia_strings::{Entries, Locale, Message, Strings};
use qordia_windows::fakes::Request;
use serde_json::{Value, json};

use crate::choosing::{by_app, desk_of, registry_of, start, window};
use crate::commands::audit;
use crate::desk_settings::{set_any, settings_page};
use crate::settings::toasts;
use crate::signing::{sign_in, sign_in_page, sign_out, signed_in_on};
use crate::support::{desk_with, manifest_with_sign_in};

/// The desk's French strings: what the manifests of `acme.toasts` and `acme.audit` say, and the
/// runtime's own text.
fn french() -> Strings {
    let pairs = [
        ("acme.toasts#title", "Notifications"),
        ("acme.toasts.place#title", "Emplacement"),
        (
            "acme.toasts.place#description",
            "Où elles s'affichent, avec {count} lignes.",
        ),
        ("acme.toasts.place=top", "En haut"),
        ("acme.audit.show#title", "Afficher le journal"),
        ("acme.audit.dock#title", "Journal"),
        ("qordia.desk#title", "Bureau"),
        ("qordia.desk.quit", "Quitter"),
        ("qordia.desk.about", "À propos de {product}"),
    ];
    in_french(&pairs)
}

/// The desk's French strings: `pairs` of a key and its text.
pub(crate) fn in_french(pairs: &[(&str, &str)]) -> Strings {
    let text =
        |(key, text): &(&str, &str)| ((*key).to_owned(), Message::String((*text).to_owned()));
    let mut strings = Strings::default();
    strings.add(
        Locale::parse("fr").unwrap(),
        pairs.iter().map(text).collect::<Entries>(),
    );
    strings
}

/// The one of `listed` whose `id` is `id`.
fn with_id<'a>(listed: &'a Value, id: &str) -> &'a Value {
    let mut listed = listed.as_array().unwrap().iter();
    listed.find(|each| each["id"] == id).unwrap()
}

#[test]
fn pages_hear_what_module_manifests_say_in_the_users_locale() {
    let mut desk = desk_of(&[toasts(), audit(), settings_page()]);
    desk.runtime = desk
        .runtime
        .with_strings(french(), Locale::parse("fr-CA").ok())
        .with_unmanaged(true);
    let (desk, opened) = start(desk);
    let (page, toasts) = (
        window(&opened, "acme.settings"),
        window(&opened, "acme.toasts"),
    );
    let shown = desk.host.text().unwrap();
    assert_eq!(
        [shown.tooltip.as_str(), &shown.lang],
        ["Test Desk (unmanaged)", "fr"]
    );
    assert_eq!(
        shown.about_labels,
        ["Desk", "Runtime", "Theme"],
        "none in French"
    );

    let settings = desk
        .call_module(&page, Command::ListSettings, &json!({}))
        .ok();
    let place = with_id(&settings, "acme.toasts.place");
    assert_eq!(place["module"]["title"], "Notifications");
    let declaration = &place["declaration"];
    assert_eq!(
        declaration["title"], "Emplacement",
        "where its manifest gives none"
    );
    assert_eq!(
        declaration["description"],
        "Où elles s'affichent, avec {count} lignes."
    );
    assert_eq!(place["labels"], json!(["corner", "En haut"]));
    let seconds = with_id(&settings, "acme.toasts.seconds");
    assert_eq!(seconds.get("labels"), None, "a setting of any value");
    let mode = with_id(&settings, "qordia.desk.themeMode");
    assert_eq!(mode["module"]["title"], "Bureau");
    assert_eq!(mode["declaration"]["title"], "Theme", "none in French");

    let commands = desk
        .call_module(&page, Command::ListCommands, &json!({}))
        .ok();
    let show = with_id(&commands, "acme.audit.show");
    assert_eq!(
        [&show["title"], &show["moduleTitle"]],
        ["Afficher le journal", "Audit log"]
    );
    let items = desk
        .call_module(&page, Command::ListDockItems, &json!({}))
        .ok();
    assert_eq!(with_id(&items, "acme.audit.dock")["title"], "Journal");
    let module = desk
        .call_module(&toasts, Command::CurrentModule, &json!({}))
        .ok();
    assert_eq!(module["title"], "Notifications");
}

#[test]
fn the_desks_own_text_follows_the_locale_the_user_picks_and_who_is_signed_in() {
    let manifest = manifest_with_sign_in();
    let mut modules = registry_of(&manifest, &[toasts(), settings_page()]);
    modules.set_locales(["en", "fr"]);
    let mut desk = desk_with(manifest, modules, Arc::default(), None);
    desk.runtime = desk.runtime.with_strings(french(), None);
    let opened = by_app(signed_in_on(&desk));
    let text = || desk.host.text().unwrap();
    assert_eq!(
        (text().quit, text().about),
        ("Quit".to_owned(), Some("About Qordia".to_owned()))
    );
    assert_eq!(text().lang, "en");

    let (page, toasts) = (
        window(&opened, "acme.settings"),
        window(&opened, "acme.toasts"),
    );
    desk.host.take();
    set_any(&desk, &page, "qordia.desk.locale", &json!("fr")).ok();
    let (shown, requests) = (text(), desk.host.take());
    assert_eq!([shown.quit.as_str(), &shown.lang], ["Quitter", "fr"]);
    assert_eq!(shown.about.as_deref(), Some("À propos de Qordia"));
    assert_eq!(
        shown.collect_diagnostics, "Collect diagnostics",
        "none in French"
    );
    let retitled = Request::Retitle(toasts, "Notifications".to_owned());
    assert!(requests.contains(&retitled), "{requests:?}");

    desk.idle();
    assert_eq!(
        text().quit,
        "Quitter",
        "the desk is still theirs while locked"
    );
    desk.come_back();
    sign_out(&desk);
    assert_eq!(text().quit, "Quit", "the user's locale is theirs");
    let english = json!({"chain": ["en"], "strings": {}});
    assert_eq!(sign_in_page(&desk, Command::GetStrings).ok(), english);
    sign_in(&desk);
    assert_eq!(text().quit, "Quitter");
    let own = json!({"about": "À propos de {product}", "quit": "Quitter"});
    let french = json!({"chain": ["fr", "en"], "strings": {"fr": own}});
    assert_eq!(
        sign_in_page(&desk, Command::GetStrings).ok(),
        french,
        "the runtime's own only"
    );
}

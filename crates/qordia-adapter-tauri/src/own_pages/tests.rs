use super::*;
use qordia_core::fakes::SequentialIdGen;
use qordia_theme::default_theme;
use qordia_theme::fakes::{default_with, stacked};
use serde_json::json;

/// A theme of Acme's, with a product name that tries to end the page's style and title.
fn acme() -> ThemeStack {
    let mut files = default_with(|manifest| {
        manifest["id"] = json!("acme.brand");
        manifest["productName"] = json!("Acme </style></title><script>x()</script>");
        manifest["assets"] = json!({
            "logo": "assets/logo.svg",
            "logoDark": "assets/logo dark.svg",
            "splash": "assets/splash.png",
            "fonts": [{ "family": "Acme Sans", "src": "assets/acme sans.woff2" }]
        });
    });
    for asset in ["logo.svg", "logo dark.svg", "splash.png", "acme sans.woff2"] {
        files.insert(format!("assets/{asset}"), b"x".to_vec());
    }
    stacked(files).unwrap()
}

#[test]
fn a_themes_pages_show_its_brand_and_nothing_in_them_can_end_where_it_is() {
    let pages = own_pages(&acme(), "Desk \"<b>\"", "1.2.3");
    assert_eq!(
        pages.at("", "/about"),
        None,
        "none before the runtime gives its text"
    );
    pages.set_text(&about_text(
        "en",
        "About </title><b>",
        ["Desk", "Runtime", "<b>"],
    ));
    let about = pages.at("", "/about").unwrap();
    for page in [&pages.splash, &about] {
        assert!(!page.contains("<script") && !page.contains("<b>"), "{page}");
        assert_eq!(page.matches("</style>").count(), 1, "{page}");
        assert_eq!(page.matches("</title>").count(), 1, "{page}");
        let face = "@font-face{font-family:\"Acme Sans\";src:url(\"/assets/acme%20sans.woff2\");\
                    font-weight:400;font-style:normal}";
        assert!(page.contains(face), "{page}");
    }
    let art = "<img class=\"art\" src=\"/assets/splash.png\"";
    assert!(pages.splash.contains(art), "{}", pages.splash);
    let logo = "<picture><source srcset=\"/assets/logo%20dark.svg\" media=\"(prefers-color-scheme: \
                dark), (forced-colors: active)\"><img class=\"logo\" src=\"/assets/logo.svg\"";
    assert!(about.contains(logo), "{about}");
    for row in ["<dd>Desk &quot;&lt;b>&quot;</dd>", "<dd>Qordia 1.2.3</dd>"] {
        assert!(about.contains(row), "{row} in {about}");
    }
    assert_eq!(pages.at("", "/splash"), Some(pages.splash.clone()));
    assert_eq!(pages.at("", "/assets/logo.svg"), None);
}

#[test]
fn the_about_page_is_made_again_in_each_locale_the_runtime_gives() {
    let theme = ThemeStack::plain(default_theme().unwrap());
    let pages = own_pages(&theme, "Test Desk", "1.2.3");
    assert_eq!(pages.about(), None);
    pages.set_text(&about_text(
        "ar",
        "حول Qordia",
        ["سطح المكتب", "وقت التشغيل", "السمة"],
    ));
    assert_eq!(pages.about().as_deref(), Some("حول Qordia"));
    let about = pages.at("", "/about").unwrap();
    for part in [
        "<html lang=\"ar\">",
        "<title>حول Qordia</title>",
        "<dl dir=\"auto\"><dt>سطح المكتب</dt><dd>Test Desk</dd>",
        "<dt>السمة</dt><dd>Qordia ",
    ] {
        assert!(about.contains(part), "{part} in {about}");
    }
    pages.set_text(&DeskText {
        about: None,
        ..about_text("en", "About Qordia", ["Desk", "Runtime", "Theme"])
    });
    assert_eq!((pages.about(), pages.at("", "/about")), (None, None));
}

#[test]
fn the_page_of_an_app_that_stopped_links_to_the_app_until_its_window_goes() {
    let theme = ThemeStack::plain(default_theme().unwrap());
    let pages = own_pages(&theme, "Test Desk", "1.2.3");
    let ids = SequentialIdGen::new();
    let [blotter, chart] = [InstanceId::generate(&ids), InstanceId::generate(&ids)];
    let text = StoppedText {
        lang: "fr".to_owned(),
        title: "<b> s'est arrêtée".to_owned(),
        why: "Elle a échoué.".to_owned(),
        again: "Recharger".to_owned(),
    };
    let app = Url::parse("https://apps.acme.example/blotter?a=1&b=\"2").unwrap();
    let at = Url::parse(&pages.stopped(&blotter, &text, &app)).unwrap();
    assert!(says_stopped(&at) && !says_stopped(&app));
    let page = pages.at("", at.path()).unwrap();
    for part in [
        "<html lang=\"fr\">",
        "<title>&lt;b> s'est arrêtée</title>",
        "<p>Elle a échoué.</p>",
        "href=\"https://apps.acme.example/blotter?a=1&amp;b=%222\">Recharger</a>",
    ] {
        assert!(page.contains(part), "{part} in {page}");
    }
    assert_eq!(pages.at("", &format!("/stopped/{chart}")), None);
    assert_eq!(pages.at("", "/stopped/"), None);
    pages.forget_stopped(&blotter);
    assert_eq!(pages.at("", at.path()), None);
}

#[test]
fn the_default_themes_pages_show_the_runtimes_name_in_its_tokens() {
    let theme = ThemeStack::plain(default_theme().unwrap());
    let pages = own_pages(&theme, "Test Desk", "1.2.3");
    pages.set_text(&about_text(
        "en",
        "About Qordia",
        ["Desk", "Runtime", "Theme"],
    ));
    let about = pages.at("", "/about").unwrap();
    assert!(
        pages.splash.contains("<main><h1>Qordia</h1></main>"),
        "{}",
        pages.splash
    );
    assert!(about.contains("<title>About Qordia</title>"), "{about}");
    for page in [&pages.splash, &about] {
        assert!(
            page.contains("@layer qordia.defaults"),
            "the theme's tokens"
        );
        assert!(
            !page.contains("@font-face") && !page.contains("<img"),
            "{page}"
        );
    }
}

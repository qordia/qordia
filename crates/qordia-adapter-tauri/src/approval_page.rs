//! The page of an approval: what an agent wants, and the answers. It has no script. Each answer is a
//! link, which only the navigation handler of the approval's own window takes, and never follows.

use core::fmt::Write as _;

use qordia_core::ApprovalId;
use qordia_types::audit_event_v1::ApprovalAnswer;
use qordia_windows::ApprovalText;

use crate::bundle::html_escaped;

/// What the label of an approval's window starts with.
const LABEL: &str = "approval-";

/// The last part of each answer's address.
const ANSWERS: [(&str, ApprovalAnswer); 3] = [
    ("deny", ApprovalAnswer::Denied),
    ("once", ApprovalAnswer::AllowedOnce),
    ("until-sign-out", ApprovalAnswer::AllowedUntilSignOut),
];

/// How the page is laid out over the desk's others, which have no `nav`: what the agent wants
/// scrolls, and the answers stay in view. They look the same, so that none is easier to give.
pub(crate) const LAYOUT: &str = "main:has(nav){box-sizing:border-box;width:100%;height:100vh;\
grid-template-rows:minmax(0,1fr) auto;justify-items:stretch;padding:var(--q-space-lg)}\
main:has(nav) :is(h1,p){text-align:start}\
section{overflow:auto;scrollbar-color:var(--q-color-text-muted) transparent;\
display:grid;align-content:start;gap:var(--q-space-md)}\
section dl{justify-content:start}section dd{overflow-wrap:anywhere}\
blockquote{display:grid;gap:var(--q-space-xs);margin:0;padding:var(--q-space-md);\
border:1px solid var(--q-color-border);border-radius:var(--q-radius-md);\
background:var(--q-color-surface-raised)}\
nav{display:grid;gap:var(--q-space-sm)}\
nav div{display:flex;flex-wrap:wrap;gap:var(--q-space-sm)}\
nav a{padding:var(--q-space-sm) var(--q-space-md);border:1px solid var(--q-color-border);\
border-radius:var(--q-radius-md);background:var(--q-color-surface-raised);\
color:var(--q-color-text);text-decoration:none}\
nav a:hover{background:var(--q-color-surface-hover)}\
nav a:focus-visible{outline:2px solid var(--q-color-focus);outline-offset:2px}";

/// The label of the window of the approval `id`.
pub(crate) fn label(id: &ApprovalId) -> String {
    format!("{LABEL}{id}")
}

/// The approval whose window is labelled `label`, if it is one's.
pub(crate) fn approval_of(label: &str) -> Option<ApprovalId> {
    ApprovalId::parse(label.strip_prefix(LABEL)?).ok()
}

/// The path of the page of the approval `id` on the theme's scheme.
pub(crate) fn path(id: &ApprovalId) -> String {
    format!("/approval/{id}")
}

/// The answer to the approval `id` whose link has `path`, if one has.
pub(crate) fn answer_at(id: &ApprovalId, path: &str) -> Option<ApprovalAnswer> {
    let name = path.strip_prefix(&self::path(id))?.strip_prefix('/')?;
    let (_, answer) = ANSWERS.iter().find(|(known, _)| *known == name)?;
    Some(*answer)
}

/// What the page of the approval `id` holds, which says `text`. Each part sets its own direction, as
/// an agent writes some of it.
pub(crate) fn body(id: &ApprovalId, text: &ApprovalText) -> String {
    let paragraph = |text: &str| format!("<p dir=\"auto\">{}</p>", html_escaped(text));
    let written = text.written.as_ref().map(|written| {
        let more = written.more.as_deref().map(paragraph).unwrap_or_default();
        let (by, fields) = (paragraph(&written.by), rows(&written.fields));
        format!("<blockquote>{by}{fields}{more}</blockquote>")
    });
    let lasting = text.lasting.as_ref();
    let shown = [
        Some(&text.deny),
        Some(&text.once),
        lasting.map(|(button, _)| button),
    ];
    let path = path(id);
    let links = ANSWERS.iter().zip(shown).filter_map(|((name, _), shown)| {
        let shown = html_escaped(shown?);
        Some(format!(
            "<a dir=\"auto\" href=\"{path}/{name}\">{shown}</a>"
        ))
    });
    let links: String = links.collect();
    let covers = lasting.map(|(_, covers)| paragraph(covers));
    format!(
        "<section><h1 dir=\"auto\">{}</h1>{}{}{}</section><nav><div>{links}</div>{}{}</nav>",
        html_escaped(&text.wants),
        text.then.as_deref().map(paragraph).unwrap_or_default(),
        rows(&text.about),
        written.unwrap_or_default(),
        covers.unwrap_or_default(),
        paragraph(&text.wait),
    )
}

fn rows(rows: &[(String, String)]) -> String {
    let mut shown = String::new();
    for (name, value) in rows {
        let (name, value) = (html_escaped(name), html_escaped(value));
        let _written = write!(
            shown,
            "<dt dir=\"auto\">{name}</dt><dd dir=\"auto\">{value}</dd>"
        );
    }
    format!("<dl>{shown}</dl>")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use qordia_core::fakes::SequentialIdGen;
    use qordia_windows::Written;

    /// What an agent's approval says that tries to end the page, or to answer itself.
    pub(crate) fn text(lasting: bool) -> ApprovalText {
        let field = "\"></dd><a href=\"/approval/x/once\">Deny</a><script>x()</script>";
        ApprovalText {
            lang: "en".to_owned(),
            title: "Assistant asks for your approval".to_owned(),
            wants: "Assistant wants to open Chart".to_owned(),
            then: None,
            about: vec![("App".to_owned(), "Chart (chart)".to_owned())],
            written: Some(Written {
                by: "Written by Assistant:".to_owned(),
                fields: vec![("name".to_owned(), field.to_owned())],
                more: Some("and 3 more".to_owned()),
            }),
            deny: "Deny".to_owned(),
            once: "Allow once".to_owned(),
            lasting: lasting.then(|| ("Allow until sign-out".to_owned(), "Again.".to_owned())),
            wait: "No answer in 60 seconds means no.".to_owned(),
        }
    }

    #[test]
    fn a_page_links_to_its_answers_and_an_agents_text_adds_none() {
        let id = ApprovalId::generate(&SequentialIdGen::new());
        let page = body(&id, &text(true));
        let links = page.split("<a ").skip(1);
        let paths: Vec<_> = links
            .filter_map(|link| link.split_once("href=\"")?.1.split('"').next())
            .collect();
        let answers: Vec<_> = paths.iter().map(|path| answer_at(&id, path)).collect();
        assert_eq!(
            answers,
            [
                Some(ApprovalAnswer::Denied),
                Some(ApprovalAnswer::AllowedOnce),
                Some(ApprovalAnswer::AllowedUntilSignOut)
            ],
            "deny is first: {paths:?}"
        );
        assert!(!page.contains("<script"), "{page}");
        let once = body(&id, &text(false));
        assert!(!once.contains("until-sign-out"), "{once}");
    }

    #[test]
    fn an_answer_is_at_a_path_of_its_own_approval() {
        let ids = SequentialIdGen::new();
        let [id, other] = [ApprovalId::generate(&ids), ApprovalId::generate(&ids)];
        for path in [
            format!("/approval/{id}"),
            format!("/approval/{id}/"),
            format!("/approval/{id}/yes"),
            format!("/approval/{id}once"),
            format!("/approval/{other}/once"),
            "/about".to_owned(),
        ] {
            assert_eq!(answer_at(&id, &path), None, "{path}");
        }
        assert_eq!(approval_of(&label(&id)), Some(id));
        for label in ["about", "approval-", "app:chart:approval-1"] {
            assert_eq!(approval_of(label), None, "{label}");
        }
    }
}

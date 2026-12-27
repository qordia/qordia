//! The categories that group the desk's apps: what the manifest says of each, and which apps are in it.

use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_types::manifest_v1 as record;
use url::Url;

use crate::check::{not_blank, within};
use crate::error::{Issue, Issues};
use crate::image::image;
use crate::location::Base;
use crate::model::{App, Manifest};

/// A category that the manifest describes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Category {
    /// What tells it from the others: its name in lower case, without the spaces around it.
    pub key: String,
    /// Its name for people.
    pub title: String,
    /// Its [`image`](crate::image()).
    pub icon: Option<Url>,
}

impl Category {
    /// The category `name` of an app, which the manifest says nothing of.
    fn named(name: &str) -> Self {
        let mut rest = name.trim().chars();
        let first = rest.next().into_iter().flat_map(char::to_uppercase);
        Self {
            key: key(name),
            title: first.chain(rest).collect(),
            icon: None,
        }
    }
}

/// What tells the category `name` from others: apps and the manifest may write it in capitals or not.
fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// The categories of `records`, in order, with every icon resolved against `base`.
pub(crate) fn check(
    records: &[record::Category],
    base: &Base,
    issues: &mut Issues,
) -> Vec<Category> {
    let fix = format!("list at most {} categories", Limit::Categories.max());
    if !within("categories", records.len(), Limit::Categories, &fix, issues) {
        return Vec::new();
    }
    let mut categories: Vec<Category> = Vec::with_capacity(records.len());
    for (i, record) in records.iter().enumerate() {
        let at = |field: &str| format!("categories[{i}].{field}");
        let fix = "name a category that apps have, such as `market data`";
        if !not_blank(&record.name, at("name"), fix, issues) {
            continue;
        }
        let mut category = Category::named(&record.name);
        if let Some(title) = &record.title {
            let fix = "give the category a title for people, or leave `title` out";
            not_blank(title, at("title"), fix, issues);
            category.title.clone_from(title);
        }
        let icon = record.icon.as_deref();
        category.icon = icon.and_then(|raw| image(raw, &at("icon"), base, issues));
        if categories.iter().any(|other| other.key == category.key) {
            let problem = format!("`{}` is already listed", record.name);
            let fix = "list each category once, in capitals or not";
            issues.push(Issue::new(at("name"), problem, fix));
            continue;
        }
        categories.push(category);
    }
    categories
}

impl Manifest {
    /// The categories of apps it describes, in manifest order.
    #[must_use]
    pub fn categories(&self) -> &[Category] {
        &self.categories
    }

    /// `apps`, some of the manifest's, by category: those it describes first, in its order, then the
    /// others, in the order that the apps have them. An app with several is in each, and a category
    /// that none of `apps` has is left out.
    pub fn by_category<'a>(
        &self,
        apps: impl Iterator<Item = &'a App>,
    ) -> Vec<(Category, Vec<&'a App>)> {
        let listed = self.categories.iter();
        let mut groups: Vec<_> = listed.map(|it| (it.clone(), Vec::new())).collect();
        let places = self.categories.iter().enumerate();
        let mut places: BTreeMap<String, usize> =
            places.map(|(i, it)| (it.key.clone(), i)).collect();
        let named = apps.flat_map(|app| app.listing.categories.iter().map(move |name| (app, name)));
        for (app, name) in named {
            let at = *places.entry(key(name)).or_insert_with(|| {
                groups.push((Category::named(name), Vec::new()));
                groups.len() - 1
            });
            // An app may name one twice.
            if let Some((_, its)) = groups.get_mut(at)
                && its.last().is_none_or(|last: &&App| last.id != app.id)
            {
                its.push(app);
            }
        }
        groups.retain(|(_, its)| !its.is_empty());
        groups
    }
}

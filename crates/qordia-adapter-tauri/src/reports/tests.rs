//! What is reported, and in which order.

use super::*;
use qordia_core::fakes::SequentialIdGen;

#[test]
fn a_window_that_keeps_changing_is_looked_at_once() {
    let (reports, ids) = (Reports::default(), SequentialIdGen::new());
    let (a, b) = (InstanceId::generate(&ids), InstanceId::generate(&ids));
    for _ in 0..100 {
        reports.add(a.clone(), News::Changed);
    }
    reports.add(b.clone(), News::Opened);
    reports.add(a.clone(), News::Closed);
    let news = [
        (a.clone(), News::Changed),
        (b, News::Opened),
        (a, News::Closed),
    ];
    assert_eq!(reports.take().news, news);
}

#[test]
fn only_the_last_title_of_a_page_is_news() {
    let (reports, ids) = (Reports::default(), SequentialIdGen::new());
    let (a, b) = (InstanceId::generate(&ids), InstanceId::generate(&ids));
    let titled = |title: &str| News::Titled(Some(PageTitle(title.to_owned())));
    for (instance, text) in [(&a, "1"), (&b, "1"), (&a, "2"), (&a, "3")] {
        reports.add(instance.clone(), titled(text));
    }
    assert_eq!(reports.take().news, [(b, titled("1")), (a, titled("3"))]);
}

#[test]
fn only_changes_wait_for_more() {
    let (reports, ids) = (Reports::default(), SequentialIdGen::new());
    let a = InstanceId::generate(&ids);
    for (news, gathers) in [
        (News::Changed, true),
        (News::Titled(None), true),
        (News::Opened, false),
        (News::Changed, false),
    ] {
        reports.add(a.clone(), news);
        assert_eq!(lock(&reports.pending).gathers(), gathers);
    }
}

#[cfg(windows)]
#[test]
fn a_window_goes_to_the_last_channel_picked() {
    let (reports, ids) = (Reports::default(), SequentialIdGen::new());
    let a = InstanceId::generate(&ids);
    let pick = |channel: Option<&str>| News::Picked(MenuPick::Channel(channel.map(str::to_owned)));
    for channel in [Some("one"), None, Some("one")] {
        reports.add(a.clone(), pick(channel));
    }
    let news = [(a.clone(), pick(None)), (a, pick(Some("one")))];
    assert_eq!(reports.take().news, news);
}

#[test]
fn a_window_made_again_does_not_count_as_closed() {
    let (reports, ids) = (Reports::default(), SequentialIdGen::new());
    let a = InstanceId::generate(&ids);
    assert!(!reports.close_rebuilt(&a), "it closes as any window does");
    reports.rebuild(a.clone());
    reports.gone(a.clone());
    assert!(!reports.rebuilt(&a));
    reports.add(a.clone(), News::Rebuilt);
    assert_eq!(reports.take().news, [(a.clone(), News::Rebuilt)]);
    reports.gone(a.clone());
    assert_eq!(reports.take().news, [(a.clone(), News::Closed)]);
    reports.rebuild(a.clone());
    assert!(reports.close_rebuilt(&a));
    assert!(reports.rebuilt(&a), "it was to close meanwhile");
}

#[test]
fn the_keyboard_is_with_the_window_that_gained_it_last() {
    let (reports, ids) = (Reports::default(), SequentialIdGen::new());
    let (a, b) = (InstanceId::generate(&ids), InstanceId::generate(&ids));
    reports.focus(a.clone(), true);
    assert_eq!(reports.take().focused, Some(a.clone()));
    reports.focus(b.clone(), true);
    let news = [(a.clone(), News::Changed), (b.clone(), News::Changed)];
    assert_eq!(reports.take().news, news, "a is without it now");
    reports.focus(a, false);
    assert_eq!(reports.take().focused, Some(b.clone()));
    reports.focus(b, false);
    assert_eq!(reports.take().focused, None);
}

#[test]
fn who_asks_for_reports_at_once_hears_once_all_there_is_was_told() {
    let (reports, ids) = (Reports::default(), SequentialIdGen::new());
    let (a, b) = (InstanceId::generate(&ids), InstanceId::generate(&ids));
    reports.add(a.clone(), News::Opened);
    thread::scope(|scope| {
        let asking = scope.spawn(|| reports.add_and_wait(&[b.clone(), a.clone()]));
        let mut taken = reports.take();
        if taken.waiting.is_empty() {
            assert_eq!(taken.news, [(a.clone(), News::Opened)]);
            taken = reports.take();
        }
        let news = [(b.clone(), News::Changed), (a.clone(), News::Changed)];
        assert!(taken.news.ends_with(&news));
        assert!(!asking.is_finished());
        for told in taken.waiting {
            told.send(()).unwrap();
        }
    });
}

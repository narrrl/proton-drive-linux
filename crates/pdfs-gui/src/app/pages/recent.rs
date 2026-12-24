//! The last few activities on the Sync page's Overview, so that the page says
//! what sync did even when it has nothing left to do. The whole feed is the
//! page's History view, in `activity.rs`.

use crate::*;

use super::activity::{burst_title, feed_row, time_label};

/// Rows shown, and log entries read for them: runs of one action and editors'
/// scratch files take several entries for one row, or none at all.
const ROWS: usize = 6;
const ENTRIES: usize = 100;

/// How often the rows are read again while they are on screen, because they
/// say how long ago something happened.
const TICK_SECS: u32 = 60;

pub(crate) struct RecentState {
    pub(crate) group: adw::PreferencesGroup,
    rows: RefCell<Vec<adw::ActionRow>>,
    /// What the rows were built from, so an unchanged list is left alone.
    painted: RefCell<Vec<FeedItem>>,
    inflight: Cell<bool>,
}

impl RecentState {
    pub(crate) fn new() -> Self {
        let all = gtk4::Button::builder()
            .label(gettext("Show All"))
            .valign(gtk4::Align::Center)
            .action_name("app.show-page")
            .action_target(&"activity".to_variant())
            .build();
        all.add_css_class("flat");
        Self {
            group: adw::PreferencesGroup::builder()
                .title(gettext("Recent Activity"))
                .header_suffix(&all)
                .visible(false)
                .build(),
            rows: RefCell::default(),
            painted: RefCell::default(),
            inflight: Cell::new(false),
        }
    }
}

pub(crate) fn wire_recent(ui: &Rc<Ui>) {
    let ui = Rc::downgrade(ui);
    glib::timeout_add_seconds_local(TICK_SECS, move || {
        let Some(ui) = ui.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if overview_visible(&ui) {
            refresh_recent(&ui);
        }
        glib::ControlFlow::Continue
    });
}

fn overview_visible(ui: &Ui) -> bool {
    ui.stack.visible_child_name().as_deref() == Some("locations")
        && ui.locations.views.visible_child_name().as_deref() == Some("overview")
}

/// Read the newest entries and show them. An answer that is none leaves the
/// rows as they are.
pub(crate) fn refresh_recent(ui: &Rc<Ui>) {
    if ui.locations.recent.inflight.replace(true) {
        return;
    }
    let rx = spawn_request(
        ui.dirs.control_socket(),
        Request::ListActivity { limit: ENTRIES },
    );
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let result = rx.recv().await;
        ui.locations.recent.inflight.set(false);
        if let Ok(Ok(Response::Activity { items })) = result
            && let Ok(now) = glib::DateTime::now_local()
        {
            paint(&ui, recent_items(&items, &now));
        }
    });
}

/// The rows for `items`, newest first. Conflicts are left out: the open ones
/// have a list of their own on the page, and the others are settled.
fn recent_items(items: &[ActivityEntry], now: &glib::DateTime) -> Vec<FeedItem> {
    let items: Vec<ActivityEntry> = items
        .iter()
        .filter(|entry| entry.kind != ActivityKind::Conflict)
        .cloned()
        .collect();
    let mut rows = feed_items(
        &items,
        ActivityFilter::All,
        None,
        Some(now),
        FeedOptions::default(),
    );
    rows.truncate(ROWS);
    for row in &mut rows {
        // No day headings here, so each row names its day.
        let (time, label) = match row {
            FeedItem::Logged { entry, when, .. } => (entry.time, when),
            FeedItem::Burst { entries, when, .. } => match entries.first() {
                Some(newest) => (newest.time, when),
                None => continue,
            },
            FeedItem::Attention { .. } | FeedItem::More { .. } => continue,
        };
        if let Ok(at) = glib::DateTime::from_unix_local(time) {
            *label = dates::relative_to(&at, now);
        }
    }
    rows
}

fn paint(ui: &Rc<Ui>, items: Vec<FeedItem>) {
    let state = &ui.locations.recent;
    if *state.painted.borrow() == items {
        return;
    }
    for row in state.rows.borrow_mut().drain(..) {
        state.group.remove(&row);
    }
    for item in &items {
        let row = match item {
            FeedItem::Logged {
                entry,
                count,
                first,
                when,
                ..
            } => feed_row(ui, entry, *count, *first, when, None, false),
            FeedItem::Burst {
                kind,
                entries,
                when,
                ..
            } => burst_summary(*kind, entries, when),
            FeedItem::Attention { .. } | FeedItem::More { .. } => continue,
        };
        state.group.add(&row);
        state.rows.borrow_mut().push(row);
    }
    state.group.set_visible(!items.is_empty());
    *state.painted.borrow_mut() = items;
}

/// A run of one action as a single line. History lists what is in it.
fn burst_summary(kind: ActivityKind, entries: &[ActivityEntry], when: &str) -> adw::ActionRow {
    let (title, names) = burst_title(kind, entries);
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(names)
        .use_markup(false)
        .title_lines(1)
        .subtitle_lines(1)
        .build();
    row.add_prefix(&gtk4::Image::from_icon_name(activity_icon(kind)));
    if let Some(newest) = entries.first() {
        row.add_suffix(&time_label(when, newest.time));
    }
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(time: i64, kind: ActivityKind, target: &str) -> ActivityEntry {
        ActivityEntry {
            time,
            kind,
            target: target.into(),
            detail: String::new(),
            ok: true,
        }
    }

    #[test]
    fn conflicts_and_scratch_files_leave_no_row() {
        let now = glib::DateTime::now_local().unwrap();
        let at = now.to_unix();
        let rows = recent_items(
            &[
                entry(at - 60, ActivityKind::Conflict, "a (sync-conflict 1).txt"),
                entry(at - 90, ActivityKind::Upload, ".goutputstream-AB12CD"),
                entry(at - 120, ActivityKind::Upload, "b.txt"),
            ],
            &now,
        );
        assert_eq!(rows.len(), 1);
        assert!(matches!(&rows[0], FeedItem::Logged { entry, .. } if entry.target == "b.txt"));
    }

    #[test]
    fn a_run_is_one_row_and_the_list_stays_short() {
        let now = glib::DateTime::now_local().unwrap();
        let at = now.to_unix();
        let kinds = [ActivityKind::Upload, ActivityKind::Trash];
        let mut items: Vec<_> = (0..40)
            .map(|i| entry(at - i, ActivityKind::Upload, &format!("{i}.jpg")))
            .collect();
        items.extend((0..40).map(|i| {
            entry(
                at - 100_000 - i * 1000,
                kinds[i as usize % 2],
                &format!("{i}.txt"),
            )
        }));
        let rows = recent_items(&items, &now);
        assert_eq!(rows.len(), ROWS);
        assert!(rows.iter().skip(1).all(|row| matches!(
            row,
            FeedItem::Logged { when, .. } if !when.is_empty()
        )));
    }
}

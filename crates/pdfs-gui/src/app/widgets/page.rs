//! What the pages of the main window are framed with, so that they all have the
//! same header, margins and column width.

use crate::*;

/// Space in px around a page's content, and around a column of rows.
const PAGE_MARGIN: i32 = 12;
pub(crate) const COLUMN_MARGIN: i32 = 18;

/// Width in px at which a column of rows stops growing. Past it, the controls
/// at the end of a row are too far from its title to be read as one.
pub(crate) const COLUMN_WIDTH: i32 = 900;
const COLUMN_TIGHTENING: i32 = 600;

/// A destination page's frame: its own header bar over the page content, the
/// way GNOME apps lay a split view out. The title sits in the middle with the
/// busy spinner beside it; the page packs its actions into the returned header
/// bar and may give the returned title a subtitle.
pub(crate) fn page_frame(
    title: &str,
    content: &impl IsA<gtk4::Widget>,
) -> (adw::ToolbarView, adw::HeaderBar, adw::WindowTitle) {
    let window_title = adw::WindowTitle::new(title, "");
    let (toolbar, header) = page_frame_with(&window_title, content);
    (toolbar, header, window_title)
}

/// [`page_frame`] with `title` in the header's title slot instead of a plain
/// title, such as a view switcher.
pub(crate) fn page_frame_with(
    title: &impl IsA<gtk4::Widget>,
    content: &impl IsA<gtk4::Widget>,
) -> (adw::ToolbarView, adw::HeaderBar) {
    let spinner = spinner();
    spinner.set_visible(false);
    BUSY_SPINNERS.with(|spinners| spinners.borrow_mut().push(spinner.clone()));
    let title_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    title_box.append(title);
    title_box.append(&spinner);

    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&title_box));
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(content));
    (toolbar, header)
}

/// The tabs of a page with several views: in the header, or along the bottom
/// edge with the page's title in the header while the window is narrow.
#[derive(Clone)]
pub(crate) struct PageTabs {
    switcher: adw::ViewSwitcher,
    title: adw::WindowTitle,
    bar: adw::ViewSwitcherBar,
}

impl PageTabs {
    pub(crate) fn set_narrow(&self, narrow: bool) {
        self.switcher.set_visible(!narrow);
        self.title.set_visible(narrow);
        self.bar.set_reveal(narrow);
    }
}

/// [`page_frame`] with the tabs of `views` for its title.
pub(crate) fn page_frame_tabbed(
    title: &str,
    views: &adw::ViewStack,
    content: &impl IsA<gtk4::Widget>,
) -> (adw::ToolbarView, adw::HeaderBar, PageTabs) {
    let tabs = PageTabs {
        switcher: adw::ViewSwitcher::builder()
            .stack(views)
            .policy(adw::ViewSwitcherPolicy::Wide)
            .build(),
        title: adw::WindowTitle::new(title, ""),
        bar: adw::ViewSwitcherBar::builder().stack(views).build(),
    };
    let slot = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    slot.append(&tabs.switcher);
    slot.append(&tabs.title);
    let (toolbar, header) = page_frame_with(&slot, content);
    toolbar.add_bottom_bar(&tabs.bar);
    tabs.set_narrow(false);
    (toolbar, header, tabs)
}

/// `child` in a centred column of [`COLUMN_WIDTH`].
pub(crate) fn column(child: &impl IsA<gtk4::Widget>) -> adw::Clamp {
    adw::Clamp::builder()
        .maximum_size(COLUMN_WIDTH)
        .tightening_threshold(COLUMN_TIGHTENING)
        .child(child)
        .build()
}

/// [`column`] for a list that scrolls by itself. The list keeps
/// [`COLUMN_MARGIN`] at its sides by CSS, so that its rows are as wide as a
/// column's.
pub(crate) fn scrollable_column(list: &gtk4::ListView) -> gtk4::ScrolledWindow {
    let clamp = adw::ClampScrollable::builder()
        .maximum_size(COLUMN_WIDTH + 2 * COLUMN_MARGIN)
        .tightening_threshold(COLUMN_TIGHTENING)
        .child(list)
        .build();
    gtk4::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&clamp)
        .build()
}

/// `child` in a [`column`] with the page's margins, scrolling vertically.
pub(crate) fn scrolled_column(child: &impl IsA<gtk4::Widget>) -> gtk4::ScrolledWindow {
    let column = column(child);
    set_margins(&column, COLUMN_MARGIN);
    // Never sideways: a subtitle can hold a full path, and letting the row grow
    // to fit one pushes the controls at its end off screen. Constrained, the
    // path ellipsizes and the controls stay reachable.
    gtk4::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&column)
        .build()
}

/// The margins of a page that uses the full width, such as a file list.
pub(crate) fn set_page_margins(widget: &impl IsA<gtk4::Widget>) {
    set_margins(widget, PAGE_MARGIN);
}

fn set_margins(widget: &impl IsA<gtk4::Widget>, margin: i32) {
    widget.set_margin_top(margin);
    widget.set_margin_bottom(margin);
    widget.set_margin_start(margin);
    widget.set_margin_end(margin);
}

/// The button a page's status shows when loading failed, hidden until then.
pub(crate) fn retry_button() -> gtk4::Button {
    let retry = gtk4::Button::builder()
        .label(gettext("Retry"))
        .halign(gtk4::Align::Center)
        .visible(false)
        .build();
    retry.add_css_class("pill");
    retry.add_css_class("suggested-action");
    retry
}

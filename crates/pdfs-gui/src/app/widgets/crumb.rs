use crate::*;

/// The "›" between two breadcrumb segments.
pub(crate) fn crumb_separator() -> gtk4::Label {
    let sep = gtk4::Label::new(Some("›"));
    sep.add_css_class("dim-label");
    sep
}

/// The last breadcrumb segment, the folder on screen: a heading rather than a
/// button. It carries a flat button's side padding (`.crumb-current`), so the
/// "›" before it sits as far from it as from the button before.
pub(crate) fn crumb_current(label: &str) -> gtk4::Widget {
    let l = gtk4::Label::builder()
        .label(label)
        .ellipsize(gtk4::pango::EllipsizeMode::Start)
        .build();
    l.add_css_class("heading");
    l.add_css_class("crumb-current");
    l.upcast()
}

/// The row that says which folder a page shows: `lead`, the way back, and the
/// breadcrumbs `crumb`, which the page fills on each load. They scroll sideways
/// rather than push what comes after them off the edge.
pub(crate) fn path_bar(lead: &impl IsA<gtk4::Widget>, crumb: &gtk4::Box) -> gtk4::Box {
    let scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::External)
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .hexpand(true)
        .propagate_natural_width(true)
        .child(crumb)
        .build();
    let bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    bar.append(lead);
    bar.append(&scroll);
    bar
}

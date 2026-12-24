//! The Places view of the Photos page: a map of every photo that says where it
//! was taken, beside a list of the towns on the part of the map on screen.
//!
//! The map and the list come from one [`Request::PhotoMap`]. Opening a town, a
//! marker or everything in view parks those photos in [`GalleryState::place`],
//! and [`load_gallery`] then pages [`Request::PhotosByUid`] instead of the
//! timeline, the way it pages an open album.

use std::ops::Range;

use pdfs_core::control::{LocationReads, MapPoint};

use super::map::PlacesMap;
use crate::reload::{Loader, replace_items};
use crate::*;

/// Edge length in px of the photo on a town's row.
const ROW_COVER: i32 = 44;

/// The page's width in px below which the list lies over the map instead of
/// beside it.
const NARROW: f64 = 640.0;

/// The photos opened from the map, newest first.
pub(crate) struct PlaceScope {
    uids: RefCell<Vec<String>>,
}

impl PlaceScope {
    pub(crate) fn len(&self) -> usize {
        self.uids.borrow().len()
    }

    /// The uids of one page.
    pub(crate) fn page(&self, offset: usize, limit: usize) -> Vec<String> {
        let uids = self.uids.borrow();
        uids[page_range(uids.len(), offset, limit)].to_vec()
    }

    /// Drop the photos of a page that are gone from the library, so that the
    /// next page starts where this one ended. Returns whether there is one.
    pub(crate) fn settle(&self, offset: usize, limit: usize, found: &[PhotoItem]) -> bool {
        let mut uids = self.uids.borrow_mut();
        let page = page_range(uids.len(), offset, limit);
        uids.splice(page, found.iter().map(|photo| photo.uid.clone()));
        offset + found.len() < uids.len()
    }
}

fn page_range(len: usize, offset: usize, limit: usize) -> Range<usize> {
    let start = offset.min(len);
    start..offset.saturating_add(limit).min(len)
}

/// One town in the list, or the photos taken far from any.
#[derive(Clone, Debug, PartialEq)]
struct PlaceRow {
    /// The town, `None` for photos far from any.
    place: Option<u32>,
    photos: usize,
    /// The newest photo taken there.
    cover: String,
}

impl PlaceRow {
    fn name(&self) -> String {
        self.place
            .and_then(pdfs_core::places::city)
            // Translators: in the list of towns beside the photo map, the photos taken far from any town.
            .map_or_else(|| gettext("Away from Towns"), |city| city.name.to_owned())
    }

    /// "Germany · 12 photos".
    fn description(&self) -> String {
        match self.place.and_then(pdfs_core::places::city) {
            Some(city) => ngettext_f(
                // Translators: {country} is a country name, {n} a number of photos.
                "{country} · {n} photo",
                "{country} · {n} photos",
                self.photos as u64,
                &[
                    ("country", &country_name(city.country)),
                    ("n", &thousands(self.photos)),
                ],
            ),
            None => photos_text(self.photos),
        }
    }
}

/// The towns of the photos `shown`, indices into `points` newest first: the one
/// with the most photos first, and photos far from any town last.
fn rows_of(points: &[MapPoint], shown: &[usize]) -> Vec<PlaceRow> {
    let mut at: HashMap<Option<u32>, usize> = HashMap::new();
    let mut rows: Vec<PlaceRow> = Vec::new();
    for point in shown.iter().filter_map(|&index| points.get(index)) {
        // A town a newer table no longer knows has no name to show.
        let place = point
            .place_id
            .filter(|&id| pdfs_core::places::city(id).is_some());
        let row = *at.entry(place).or_insert_with(|| {
            rows.push(PlaceRow {
                place,
                photos: 0,
                cover: point.uid.clone(),
            });
            rows.len() - 1
        });
        rows[row].photos += 1;
    }
    // Stable: towns with as many photos stay in the order last visited.
    rows.sort_by_key(|row| (row.place.is_none(), std::cmp::Reverse(row.photos)));
    rows
}

fn photos_text(count: usize) -> String {
    ngettext_f(
        "{n} photo",
        "{n} photos",
        count as u64,
        &[("n", &thousands(count))],
    )
}

/// The Places view's widgets and what it has loaded.
pub(crate) struct PlacesPage {
    root: adw::BreakpointBin,
    pub(crate) map: Rc<PlacesMap>,
    split: adw::OverlaySplitView,
    count: gtk4::Label,
    towns: gtk4::Label,
    view_photos: gtk4::Button,
    rows: gio::ListStore,
    list: gtk4::ListView,
    /// The list, or the status page in its place.
    panel: gtk4::Stack,
    status: adw::StatusPage,
    notice: Notice,
    loader: Rc<Loader>,
    /// A listing is on its way, and another one was asked for meanwhile.
    loading: Cell<bool>,
    again: Cell<bool>,
    /// The map has photos to show, or is known to have none.
    loaded: Cell<bool>,
    /// The photos changed while the view was out of sight.
    pub(crate) stale: Cell<bool>,
}

/// The card under the list about photos whose location is not known yet.
struct Notice {
    root: gtk4::Box,
    text: gtk4::Label,
    bar: gtk4::ProgressBar,
    button: gtk4::Button,
    /// Whether clicking the button starts reading or stops it.
    starts: Cell<bool>,
}

impl Notice {
    fn new() -> Self {
        let text = gtk4::Label::builder().wrap(true).xalign(0.0).build();
        text.add_css_class("caption");
        let bar = gtk4::ProgressBar::new();
        let button = gtk4::Button::builder().halign(gtk4::Align::Start).build();
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        root.add_css_class("card");
        root.add_css_class("places-notice");
        root.append(&text);
        root.append(&bar);
        root.append(&button);
        root.set_visible(false);
        Self {
            root,
            text,
            bar,
            button,
            starts: Cell::new(true),
        }
    }

    /// Say how far the daemon has got: with Proton's own metadata first, then
    /// with the photo files, which it reads only once asked to.
    fn sync(&self, reads: LocationReads, mapping: Option<MappingProgress>) {
        let reading = reads.enabled && reads.left > 0;
        self.starts.set(!reading);
        self.root
            .set_visible(mapping.is_some() || reading || reads.left > 0);
        self.bar.set_visible(mapping.is_some() || reading);
        self.button.set_visible(mapping.is_none());
        let (done, total) = match mapping {
            Some(MappingProgress { done, total }) => (done, total),
            None => (reads.read, reads.read + reads.left),
        };
        self.bar.set_fraction(done as f64 / total.max(1) as f64);
        let (done, total) = (thousands(done), thousands(total));
        let args = [("done", done.as_str()), ("total", total.as_str())];
        if mapping.is_some() {
            // Translators: {done} and {total} are numbers of photos.
            let text = gettext_f("Mapping photos: {done} of {total}", &args);
            self.text.set_label(&text);
        } else if reading {
            let text = gettext_f(
                // Translators: {done} and {total} are numbers of photos. The app reads the photo files to find out where the photos were taken.
                "Looking in your photos for where they were taken: {done} of {total}",
                &args,
            );
            self.text.set_label(&text);
            self.button.set_label(&pgettext("verb", "Stop"));
        } else {
            self.text.set_label(&ngettext_f(
                "Proton doesn't know where {n} photo was taken. The photo itself may say. Looking downloads up to 4 MB, once.",
                "Proton doesn't know where {n} photos were taken. The photos themselves may say. Looking downloads up to 4 MB of each, once.",
                reads.left as u64,
                &[("n", &thousands(reads.left))],
            ));
            self.button.set_label(&gettext("Look in Photos"));
        }
    }
}

impl PlacesPage {
    pub(crate) fn new() -> Rc<Self> {
        let map = PlacesMap::new();
        map.widget().add_css_class("card");
        map.widget().add_css_class("places-map-frame");

        let count = gtk4::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        count.add_css_class("heading");
        let towns = gtk4::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        towns.add_css_class("caption");
        towns.add_css_class("dim-label");
        let counts = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        counts.set_hexpand(true);
        counts.append(&count);
        counts.append(&towns);
        let view_photos = gtk4::Button::builder()
            .label(gettext("View Photos"))
            .tooltip_text(gettext("Open the photos on this part of the map"))
            .valign(gtk4::Align::Center)
            .sensitive(false)
            .build();
        let head = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        head.append(&counts);
        head.append(&view_photos);

        let rows = gio::ListStore::new::<BoxedAnyObject>();
        let list = gtk4::ListView::builder()
            .model(&gtk4::NoSelection::new(Some(rows.clone())))
            .single_click_activate(true)
            .build();
        list.add_css_class("navigation-sidebar");
        list.add_css_class("places-list");
        list.update_property(&[gtk4::accessible::Property::Label(&gettext(
            "Towns on this part of the map",
        ))]);
        let scroller = gtk4::ScrolledWindow::builder()
            .vexpand(true)
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .child(&list)
            .build();
        let status = adw::StatusPage::builder().vexpand(true).build();
        status.add_css_class("compact");
        let panel = gtk4::Stack::new();
        panel.set_vexpand(true);
        panel.add_named(&gtk4::Box::default(), Some("blank"));
        panel.add_named(&scroller, Some("list"));
        panel.add_named(&status, Some("status"));

        let notice = Notice::new();
        let side = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        side.add_css_class("places-side");
        side.append(&head);
        side.append(&panel);
        side.append(&notice.root);

        let split = adw::OverlaySplitView::builder()
            .content(map.widget())
            .sidebar(&side)
            .sidebar_position(gtk4::PackType::End)
            .min_sidebar_width(260.0)
            .max_sidebar_width(340.0)
            .sidebar_width_fraction(0.32)
            .build();
        split.add_css_class("places-split");
        split.connect_collapsed_notify(|split| {
            if split.is_collapsed() {
                split.add_css_class("collapsed");
            } else {
                split.remove_css_class("collapsed");
            }
        });
        // Over the map there is no room for both, so a button brings the list.
        let show_list = gtk4::ToggleButton::builder()
            .icon_name("view-list-symbolic")
            .tooltip_text(gettext("Towns on this part of the map"))
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::Start)
            .margin_top(12)
            .margin_end(12)
            .build();
        show_list.add_css_class("osd");
        show_list.add_css_class("circular");
        split
            .bind_property("collapsed", &show_list, "visible")
            .sync_create()
            .build();
        split
            .bind_property("show-sidebar", &show_list, "active")
            .sync_create()
            .bidirectional()
            .build();
        map.widget().add_overlay(&show_list);

        let root = adw::BreakpointBin::builder()
            .width_request(300)
            .height_request(240)
            .hexpand(true)
            .vexpand(true)
            .child(&split)
            .build();
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            NARROW,
            adw::LengthUnit::Sp,
        ));
        narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
        narrow.add_setter(&split, "show-sidebar", Some(&false.to_value()));
        root.add_breakpoint(narrow);

        Rc::new(Self {
            root,
            map,
            split,
            count,
            towns,
            view_photos,
            rows,
            list,
            loader: Loader::new(&panel),
            panel,
            status,
            notice,
            loading: Cell::new(false),
            again: Cell::new(false),
            loaded: Cell::new(false),
            stale: Cell::new(false),
        })
    }

    pub(crate) fn widget(&self) -> &adw::BreakpointBin {
        &self.root
    }

    fn show_status(&self, icon: &str, title: &str, description: &str) {
        self.status.set_icon_name(Some(icon));
        self.status.set_title(title);
        self.status
            .set_description(Some(&glib::markup_escape_text(description)));
        self.panel.set_visible_child_name("status");
    }

    /// List the towns on the part of the map on screen.
    fn update(&self) {
        if !self.loaded.get() {
            return;
        }
        let shown = self.map.in_view();
        let (total, rows) = self
            .map
            .with_points(|points| (points.len(), rows_of(points, &shown)));
        let towns = rows.iter().filter(|row| row.place.is_some()).count();
        replace_items(&self.rows, &rows);
        self.count.set_label(&photos_text(shown.len()));
        self.towns.set_label(&ngettext_f(
            "in {n} place",
            "in {n} places",
            towns as u64,
            &[],
        ));
        self.towns.set_visible(towns > 0);
        self.view_photos.set_sensitive(!shown.is_empty());
        if total == 0 {
            self.show_status(
                "mark-location-symbolic",
                &gettext("No places"),
                &gettext("Photos that say where they were taken show up here."),
            );
        } else if shown.is_empty() {
            self.show_status(
                "mark-location-symbolic",
                &gettext("No Photos Here"),
                &gettext("None were taken on this part of the map."),
            );
        } else {
            self.panel.set_visible_child_name("list");
        }
    }

    /// Say why there is no listing, and show no photos in its place.
    fn fail(&self, icon: &str, title: &str, description: &str) {
        self.loaded.set(false);
        self.map.clear();
        self.rows.remove_all();
        self.count.set_label("");
        self.towns.set_label("");
        self.view_photos.set_sensitive(false);
        self.notice.root.set_visible(false);
        self.show_status(icon, title, description);
    }

    /// Forget the photos shown, because some were just hidden.
    pub(crate) fn forget(&self) {
        self.loaded.set(false);
        self.map.clear();
        self.rows.remove_all();
        self.panel.set_visible_child_name("blank");
    }
}

/// Whether the Places view is what the Photos page shows.
pub(crate) fn places_shown(ui: &Ui) -> bool {
    ui.gallery.content.visible_child_name().as_deref() == Some("places")
}

/// Show the Places view and read it again, which changes nothing on screen
/// when nothing changed. Called when the Places toggle goes on.
pub(crate) fn show_places(ui: &Rc<Ui>) {
    show_places_as_left(ui);
    load_places(ui);
}

/// Show the Places view where the map was left. The timeline's filters do not
/// apply to places, so they go.
pub(crate) fn show_places_as_left(ui: &Rc<Ui>) {
    close_place(ui);
    close_album(ui);
    ui.gallery.filters.set_visible(false);
    ui.gallery.content.set_visible_child_name("places");
    if ui.gallery.places.stale.get() {
        load_places(ui);
    }
}

/// Read where the photos were taken. What is on screen stays there and changes
/// in place, without the map moving.
pub(crate) fn load_places(ui: &Rc<Ui>) {
    let page = ui.gallery.places.clone();
    if page.loading.replace(true) {
        page.again.set(true);
        return;
    }
    page.stale.set(false);
    let weak = Rc::downgrade(&page);
    let ticket = page.loader.refresh(move || {
        if let Some(page) = weak.upgrade()
            && !page.loaded.get()
        {
            page.show_status(
                "mark-location-symbolic",
                &gettext("Loading places…"),
                &gettext("Finding where your photos were taken."),
            );
        }
    });
    let rx = spawn_request(ui.dirs.control_socket(), Request::PhotoMap);
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let result = rx.recv().await;
        drop(ticket);
        page.loading.set(false);
        // What was asked for meanwhile is newer than this answer.
        if page.again.replace(false) {
            load_places(&ui);
            return;
        }
        match result {
            Ok(Ok(Response::PhotoMap {
                points,
                reads,
                mapping,
            })) => {
                page.notice.sync(reads, mapping);
                page.loaded.set(true);
                // The map lists the towns itself once it has the new photos.
                if !page.map.set_points(points) {
                    page.update();
                }
            }
            Ok(Ok(Response::Error { message, .. })) => page.fail(
                "dialog-warning-symbolic",
                &gettext("Couldn't load places"),
                &message,
            ),
            // The photos on the map are still where they were taken.
            _ if page.loaded.get() => page.stale.set(true),
            _ => page.fail(
                "network-offline-symbolic",
                &gettext("Not connected"),
                &gettext("The Proton Drive service didn't respond."),
            ),
        }
    });
}

/// Get the map the thumbnail of a photo it marks, through the gallery's
/// thumbnail pipeline.
fn want_map_cover(ui: &Rc<Ui>, uid: &str) {
    let cached = ui.gallery.photo_tex.borrow().get(uid).cloned();
    if let Some(texture) = cached {
        ui.gallery.places.map.set_cover(uid, &texture);
        return;
    }
    if ui.gallery.photo_nothumb.borrow().contains(uid) {
        return;
    }
    ui.gallery.map_covers.borrow_mut().insert(uid.to_owned());
    let mut queue = ui.gallery.thumb_queue.borrow_mut();
    if !queue.iter().any(|queued| queued == uid) {
        queue.push_back(uid.to_owned());
    }
    drop(queue);
    schedule_thumbs(ui);
}

/// The rows of the town list. Clicking one opens its photos; its button takes
/// the map there.
fn row_factory(ui: &Rc<Ui>) -> gtk4::SignalListItemFactory {
    let factory = gtk4::SignalListItemFactory::new();
    let ui = Rc::downgrade(ui);
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let picture = gtk4::Picture::builder()
            .content_fit(gtk4::ContentFit::Cover)
            .can_shrink(true)
            .build();
        let placeholder = gtk4::Image::from_icon_name("mark-location-symbolic");
        placeholder.add_css_class("dim-label");
        let cover = gtk4::Overlay::new();
        cover.set_child(Some(&placeholder));
        cover.add_overlay(&picture);
        cover.set_size_request(ROW_COVER, ROW_COVER);
        cover.set_valign(gtk4::Align::Center);
        cover.set_overflow(gtk4::Overflow::Hidden);
        cover.add_css_class("places-cover");

        let label = |class: &str| {
            let label = gtk4::Label::builder()
                .xalign(0.0)
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .build();
            label.add_css_class(class);
            label
        };
        let name = label("body");
        let description = label("caption");
        description.add_css_class("dim-label");
        let labels = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        labels.set_hexpand(true);
        labels.set_valign(gtk4::Align::Center);
        labels.append(&name);
        labels.append(&description);

        let locate = gtk4::Button::builder()
            .icon_name("pdfs-locate-symbolic")
            .tooltip_text(gettext("Show on Map"))
            .valign(gtk4::Align::Center)
            .build();
        locate.add_css_class("flat");
        locate.add_css_class("circular");

        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        row.append(&cover);
        row.append(&labels);
        row.append(&locate);
        item.set_child(Some(&row));

        let weak = item.downgrade();
        let ui_locate = ui.clone();
        locate.connect_clicked(move |_| {
            if let (Some(ui), Some(row)) =
                (ui_locate.upgrade(), weak.upgrade().and_then(|i| row_of(&i)))
            {
                let page = &ui.gallery.places;
                let photos = town_photos(page, row.place);
                if page.split.is_collapsed() {
                    page.split.set_show_sidebar(false);
                }
                page.map.show_photos(&photos);
            }
        });

        // A row is given one town after another while the list scrolls.
        let ui = ui.clone();
        let shown = RefCell::new(String::new());
        item.connect_item_notify(move |item| {
            let Some(ui) = ui.upgrade() else {
                return;
            };
            let previous = shown.take();
            if !previous.is_empty() {
                ui.gallery
                    .release_thumb(&previous, |waiting| waiting == &picture);
            }
            picture.set_paintable(gtk4::gdk::Paintable::NONE);
            let Some(row) = row_of(item) else {
                return;
            };
            name.set_label(&row.name());
            description.set_label(&row.description());
            want_cover(&ui, row.cover.clone(), &picture);
            schedule_thumbs(&ui);
            shown.replace(row.cover);
        });
    });
    factory
}

fn row_of(item: &gtk4::ListItem) -> Option<PlaceRow> {
    let object = item.item().and_downcast::<BoxedAnyObject>()?;
    let row = object.borrow::<PlaceRow>().clone();
    Some(row)
}

/// The photos of town `place` on the part of the map on screen, as the list
/// counts them.
fn town_photos(page: &PlacesPage, place: Option<u32>) -> Vec<usize> {
    let shown = page.map.in_view();
    page.map.with_points(|points| {
        shown
            .into_iter()
            .filter(|&index| {
                let of = points[index]
                    .place_id
                    .filter(|&id| pdfs_core::places::city(id).is_some());
                of == place
            })
            .collect()
    })
}

/// Open the photos `indices` of the map in the gallery's grid.
fn open_photos(ui: &Rc<Ui>, indices: &[usize]) -> Option<Rc<PlaceScope>> {
    let (uids, rows) = ui.gallery.places.map.with_points(|points| {
        let uids: Vec<String> = indices
            .iter()
            .filter_map(|&index| points.get(index))
            .map(|point| point.uid.clone())
            .collect();
        (uids, rows_of(points, indices))
    });
    let (title, subtitle) = match &rows[..] {
        [] => return None,
        [town] => (town.name(), town.description()),
        // Translators: the title over the photos of several towns, opened from the map.
        _ => (gettext("Photos on the Map"), photos_text(uids.len())),
    };
    let scope = Rc::new(PlaceScope {
        uids: RefCell::new(uids),
    });
    ui.gallery.title.set_title(&title);
    ui.gallery.title.set_subtitle(&subtitle);
    *ui.gallery.place.borrow_mut() = Some(scope.clone());
    ui.gallery.timeline_stale.set(true);

    // As in an album: no filters, no Upload, no view switch — back leads out.
    ui.gallery.filters.set_visible(false);
    sync_header(ui);
    ui.gallery.kind.set(None);
    ui.gallery.range.set(None);

    ui.gallery.content.set_visible_child_name("timeline");
    load_gallery(ui, false);
    Some(scope)
}

/// Open the photo at `index` in the lightbox, which then steps through the
/// photos on the part of the map on screen.
///
/// The lightbox steps through the gallery's model, so those photos are opened
/// behind it. Closing the lightbox goes back to the map rather than leaving
/// the user in a grid they never asked for.
fn open_photo_among(ui: &Rc<Ui>, index: usize) {
    let page = &ui.gallery.places;
    let Some(uid) = page
        .map
        .with_points(|points| points.get(index).map(|point| point.uid.clone()))
    else {
        return;
    };
    let mut photos = page.map.in_view();
    // Its marker can reach onto the screen from just outside it.
    if let Err(at) = photos.binary_search(&index) {
        photos.insert(at, index);
    }
    if photos.iter().position(|&i| i == index) >= Some(PHOTOS_PAGE) {
        ui.gallery.burst.set(true);
    }
    if let Some(scope) = open_photos(ui, &photos) {
        view_when_loaded(ui, scope, uid);
    }
}

/// Whether `scope` is what the gallery shows.
fn is_open(ui: &Ui, scope: &Rc<PlaceScope>) -> bool {
    ui.gallery
        .place
        .borrow()
        .as_ref()
        .is_some_and(|open| Rc::ptr_eq(open, scope))
}

fn view_when_loaded(ui: &Rc<Ui>, scope: Rc<PlaceScope>, uid: String) {
    let ui_page = ui.clone();
    ui.gallery.page_waiters.borrow_mut().push(Box::new(move || {
        let ui = ui_page;
        // The user went elsewhere while the photos loaded: whatever page lands
        // now belongs to that, and must not pop the lightbox up over it.
        if !is_open(&ui, &scope) {
            return;
        }
        if find_photo_index(&ui.gallery.model, &uid).is_some() {
            let window = open_photo_viewer(&ui, uid);
            let ui_close = ui.clone();
            window.connect_close_request(move |_| {
                // Only if the lightbox still shows these photos: "Show on Map"
                // in the lightbox has already moved on by itself.
                if is_open(&ui_close, &scope) {
                    show_places_as_left(&ui_close);
                }
                glib::Propagation::Proceed
            });
        } else if ui.gallery.has_more.get() {
            view_when_loaded(&ui, scope, uid);
            ui.gallery.burst.set(true);
            load_gallery(&ui, true);
        }
    }));
}

/// Leave the photos opened from the map, restoring the timeline's header. A
/// no-op when none are open.
pub(crate) fn close_place(ui: &Rc<Ui>) {
    if ui.gallery.place.borrow_mut().take().is_none() {
        return;
    }
    ui.gallery.title.set_title(&gettext("Photos"));
    sync_header(ui);
}

/// Start or stop reading photo files for their location.
fn toggle_location_reads(ui: &Rc<Ui>) {
    let notice = &ui.gallery.places.notice;
    let on = notice.starts.get();
    notice.button.set_sensitive(false);
    let rx = spawn_request(ui.dirs.control_socket(), Request::SetLocationReads { on });
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let result = rx.recv().await;
        ui.gallery.places.notice.button.set_sensitive(true);
        let failed = if on {
            gettext("Couldn't start looking in photos")
        } else {
            gettext("Couldn't stop looking in photos")
        };
        match result {
            Ok(Ok(Response::Ok { .. })) => load_places(&ui),
            Ok(Ok(Response::Error { message, kind })) => {
                toast_failure(&ui, &failed, &message, kind)
            }
            _ => toast_error(&ui, &failed, ""),
        }
    });
}

/// Wire the Places toggle of the view switcher, the map and the list.
pub(crate) fn wire_places(ui: &Rc<Ui>) {
    let ui_places = ui.clone();
    ui.gallery.view_switch.connect_changed(move |view| {
        if view == VIEW_PLACES {
            show_places(&ui_places);
        }
    });

    let page = &ui.gallery.places;
    page.list.set_factory(Some(&row_factory(ui)));
    let ui_row = ui.clone();
    page.list.connect_activate(move |list, position| {
        let row = list
            .model()
            .and_then(|rows| rows.item(position))
            .and_downcast::<BoxedAnyObject>()
            .map(|object| object.borrow::<PlaceRow>().place);
        if let Some(place) = row {
            let photos = town_photos(&ui_row.gallery.places, place);
            open_photos(&ui_row, &photos);
        }
    });
    let ui_view = ui.clone();
    page.view_photos.connect_clicked(move |_| {
        let photos = ui_view.gallery.places.map.in_view();
        open_photos(&ui_view, &photos);
    });
    let ui_notice = ui.clone();
    page.notice
        .button
        .connect_clicked(move |_| toggle_location_reads(&ui_notice));

    let map = &page.map;
    let ui_open = ui.clone();
    map.connect_open(move |photos| match photos[..] {
        [one] => open_photo_among(&ui_open, one),
        _ => {
            open_photos(&ui_open, &photos);
        }
    });
    let ui_cover = ui.clone();
    map.connect_want_cover(move |uid| want_map_cover(&ui_cover, uid));
    let weak = Rc::downgrade(page);
    map.connect_settled(move || {
        if let Some(page) = weak.upgrade() {
            page.update();
        }
    });
    map.set_online(ui.dirs.load_config().online_map, ui.dirs.cache_dir());
}

/// Switch to the Places map and zoom in on `(latitude, longitude)`, where a
/// photo in the viewer was taken.
pub(crate) fn show_on_map(ui: &Rc<Ui>, latitude: f64, longitude: f64) {
    if ui.gallery.view_switch.active() == VIEW_PLACES {
        // Already in Places, perhaps inside a town: back out to the map.
        show_places(ui);
    } else {
        ui.gallery.view_switch.set_active(VIEW_PLACES);
    }
    ui.gallery.places.map.show_spot(latitude, longitude);
}

#[cfg(test)]
mod tests {
    use super::*;

    const BERLIN: u32 = 2_950_159;
    const PARIS: u32 = 2_988_507;

    fn points(places: &[Option<u32>]) -> Vec<MapPoint> {
        places
            .iter()
            .enumerate()
            .map(|(index, &place_id)| MapPoint {
                uid: format!("p{index}"),
                capture_time: 100 - index as i64,
                latitude: 0.0,
                longitude: 0.0,
                place_id,
            })
            .collect()
    }

    #[test]
    fn towns_are_listed_by_their_photos_in_view() {
        let points = points(&[None, Some(PARIS), Some(BERLIN), Some(BERLIN), None, None]);
        let summary = |shown: &[usize]| -> Vec<(Option<u32>, usize, String)> {
            rows_of(&points, shown)
                .into_iter()
                .map(|row| (row.place, row.photos, row.cover))
                .collect()
        };
        assert_eq!(
            summary(&[0, 1, 2, 3, 4, 5]),
            [
                (Some(BERLIN), 2, "p2".to_owned()),
                (Some(PARIS), 1, "p1".to_owned()),
                (None, 3, "p0".to_owned()),
            ]
        );
        assert_eq!(summary(&[3]), [(Some(BERLIN), 1, "p3".to_owned())]);
        assert!(summary(&[]).is_empty());
    }

    fn scope(uids: &[&str]) -> PlaceScope {
        PlaceScope {
            uids: RefCell::new(uids.iter().map(|uid| (*uid).to_owned()).collect()),
        }
    }

    fn photo(uid: &str) -> PhotoItem {
        PhotoItem {
            uid: uid.into(),
            capture_time: 0,
            thumb_path: None,
            name: None,
            ratio: None,
            no_thumb: false,
            kind: PhotoKind::Photo,
            favorite: false,
            group_size: 1,
            has_raw: false,
            place_id: None,
        }
    }

    /// A photo deleted since the map was drawn must not shift the pages after
    /// it, which would skip one photo for each.
    #[test]
    fn a_photo_gone_from_a_page_leaves_no_gap() {
        let scope = scope(&["a", "b", "c", "d", "e"]);
        assert_eq!(scope.page(0, 3), ["a", "b", "c"]);
        assert!(scope.settle(0, 3, &[photo("a"), photo("c")]));
        assert_eq!(scope.len(), 4);
        assert_eq!(scope.page(2, 3), ["d", "e"]);
        assert!(!scope.settle(2, 3, &[photo("d"), photo("e")]));
        assert!(scope.page(9, 3).is_empty());
    }
}

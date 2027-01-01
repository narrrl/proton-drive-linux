//! The map of the Places view: every photo with a known location, where it
//! was taken. Photos that would overlap share a marker with their count, and
//! clicking it goes closer until they part. Clicking a single photo opens it,
//! and photos taken on one spot, which never part, open together.
//!
//! Markers come from a [`MarkerIndex`], which groups the whole library once
//! per zoom level, so dragging the map never regroups what is on it.
//!
//! Underneath are up to two maps. The outline is drawn from Natural Earth's
//! 1:50m land polygons and country borders (public domain) and is always
//! there. Over it go tiles ([`tiles`]) wherever they have arrived: the offline
//! basemap installed with the app, which needs no network and tells nobody
//! anything, or, when turned on in Preferences, the street map from
//! OpenFreeMap.

mod camera;
mod canvas;
mod layer;
mod mvt;
mod tiles;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use gtk4::{cairo, gdk, graphene, gsk};
use pdfs_core::control::MapPoint;
// Markers group the same way in every Proton gallery app.
use proton_gallery_rs::markers::{Marker, MarkerIndex};
use proton_gallery_rs::places::{World, bubble_radius, compact_count, project};

use self::camera::{Size, View, bounds_of};
use self::canvas::Canvas;
use self::layer::{Taken, TileLayer, color, paint_outline, rect};
use self::tiles::{Done, Source, Tiles};
use crate::*;

/// How far in the map zooms, as a multiple of the whole world fitting the
/// widget: far enough for photos in one town to part on the outline and the
/// basemap, and down to single streets on the street map.
const MAX_ZOOM: f64 = 8192.0;
const ONLINE_MAX_ZOOM: f64 = 65536.0;

/// How close "show all" zooms onto a single spot, the same way.
const FIT_MAX_ZOOM: f64 = 64.0;

/// The scale, in px per world width, a single photo's spot is shown at.
const SPOT_SCALE: f64 = 524_288.0;

/// The zoom step of one scroll notch, and of the buttons and keys.
const ZOOM_STEP: f64 = 1.35;
const BUTTON_ZOOM_STEP: f64 = 2.0;

/// How far an arrow key moves the map, as a part of its size.
const PAN_STEP: f64 = 0.25;

/// How long, in ms, a step takes to play, and a flight to somewhere else.
const STEP_MS: u32 = 160;
const FLIGHT_MS: u32 = 450;

/// How long the map rests before the page is told what is on it.
const SETTLE: Duration = Duration::from_millis(150);

/// A press that moves less than this many px is a click, not a drag.
const CLICK_SLOP: f64 = 4.0;

/// Room in px kept around framed photos: a large marker, and the buttons.
const FRAME_MARGIN: f64 = 84.0;

/// Edge in px of the square a marker's photo is scaled down to once, and how
/// many of them are kept, 64 KiB each.
const COVER_PX: i32 = 128;
const COVER_CACHE: usize = 1024;

/// How many town names a marker's tooltip lists.
const TOOLTIP_NAMES: usize = 5;

/// The located photos, newest first, and how they group.
#[derive(Default)]
struct Library {
    points: Vec<MapPoint>,
    /// Each point projected.
    spots: Vec<World>,
    index: MarkerIndex,
}

impl Library {
    fn new(points: Vec<MapPoint>) -> Self {
        let spots: Vec<World> = points
            .iter()
            .map(|p| project(p.latitude, p.longitude))
            .collect();
        let index = MarkerIndex::new(&spots);
        Self {
            points,
            spots,
            index,
        }
    }
}

struct MapState {
    library: Rc<Library>,
    /// Marker photos by photo uid, with the draw they were last shown in.
    covers: HashMap<String, (gdk::Texture, u64)>,
    asked: HashSet<String>,
    /// Counts draws, for dropping the covers shown longest ago.
    draws: u64,
    view: View,
    /// Where a running animation will end.
    target: Option<View>,
    /// False until the view has been fitted to the photos at a real size, and
    /// again whenever new photos arrive before the user moved the map.
    fitted: bool,
    moved: bool,
    pointer: (f64, f64),
    /// The view a drag, and a pinch, started from.
    drag_origin: Option<View>,
    pinch_origin: Option<View>,
    tiles: Option<TileLayer>,
    /// Whether the street map is turned on in Preferences.
    street_map: bool,
    /// The installed basemap, if any.
    basemap: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    /// The spot [`PlacesMap::show_spot`] went to, ringed until the map is
    /// fitted to all photos again.
    pin: Option<World>,
}

/// Asks for the thumbnail of the photo with this uid.
type WantCover = Box<dyn Fn(&str)>;

/// What the map asks of the app around it.
#[derive(Default)]
struct Hooks {
    /// Open these photos, as indices into the points, newest first.
    open: Option<Box<dyn Fn(Vec<usize>)>>,
    /// Get a photo's thumbnail: the app answers with [`PlacesMap::set_cover`].
    want_cover: Option<WantCover>,
    /// The map came to rest.
    settled: Option<Box<dyn Fn()>>,
}

/// The Places map widget.
pub(crate) struct PlacesMap {
    root: gtk4::Overlay,
    canvas: Canvas,
    credit: gtk4::Label,
    /// The buttons over the map.
    buttons: gtk4::Box,
    state: RefCell<MapState>,
    hooks: RefCell<Hooks>,
    flight: RefCell<Option<adw::TimedAnimation>>,
    settling: RefCell<Option<glib::SourceId>>,
    /// Counts [`Self::set_points`] calls, so a slow grouping of an older
    /// library never replaces a newer one.
    generation: Cell<u64>,
    /// Counts the tile workers started: what an earlier one still finishes
    /// belongs to a map that is gone.
    tile_worker: Cell<u64>,
}

impl PlacesMap {
    pub(crate) fn new() -> Rc<Self> {
        let canvas = Canvas::new();
        canvas.set_hexpand(true);
        canvas.set_vexpand(true);
        canvas.set_has_tooltip(true);
        canvas.set_focusable(true);
        canvas.set_overflow(gtk4::Overflow::Hidden);
        canvas.add_css_class("places-map");
        canvas.update_property(&[gtk4::accessible::Property::Label(&gettext(
            "Map of where your photos were taken",
        ))]);

        let zoom_in = map_button("zoom-in-symbolic", &gettext("Zoom In"));
        let zoom_out = map_button("zoom-out-symbolic", &gettext("Zoom Out"));
        let fit = map_button("zoom-fit-best-symbolic", &gettext("Show All Photos"));
        let zoom = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        zoom.add_css_class("linked");
        zoom.append(&zoom_in);
        zoom.append(&zoom_out);
        let buttons = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        buttons.set_halign(gtk4::Align::End);
        buttons.set_valign(gtk4::Align::End);
        buttons.set_margin_bottom(36);
        buttons.set_margin_end(12);
        buttons.append(&fit);
        buttons.append(&zoom);

        let credit = gtk4::Label::builder()
            .use_markup(true)
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::End)
            .visible(false)
            .build();
        credit.add_css_class("places-map-credit");
        credit.add_css_class("caption");

        let root = gtk4::Overlay::new();
        root.set_child(Some(&canvas));
        root.add_overlay(&buttons);
        root.add_overlay(&credit);
        root.set_overflow(gtk4::Overflow::Hidden);

        let map = Rc::new(Self {
            root,
            canvas,
            credit,
            buttons,
            state: RefCell::new(MapState {
                library: Rc::default(),
                covers: HashMap::new(),
                asked: HashSet::new(),
                draws: 0,
                view: View::world(1.0),
                target: None,
                fitted: false,
                moved: false,
                pointer: (0.0, 0.0),
                drag_origin: None,
                pinch_origin: None,
                tiles: None,
                street_map: false,
                basemap: tiles::find_basemap(),
                cache_dir: None,
                pin: None,
            }),
            hooks: RefCell::default(),
            flight: RefCell::default(),
            settling: RefCell::default(),
            generation: Cell::new(0),
            tile_worker: Cell::new(0),
        });

        let weak = Rc::downgrade(&map);
        map.canvas.connect_paint(move |snapshot| {
            if let Some(map) = weak.upgrade() {
                map.paint(snapshot);
            }
        });
        let weak = Rc::downgrade(&map);
        adw::StyleManager::default().connect_dark_notify(move |_| {
            if let Some(map) = weak.upgrade() {
                map.canvas.queue_draw();
            }
        });
        map.wire(&zoom_in, &zoom_out, &fit);
        map
    }

    pub(crate) fn widget(&self) -> &gtk4::Overlay {
        &self.root
    }

    /// What clicking photos does: it gets their indices into the points,
    /// newest first.
    pub(crate) fn connect_open(&self, f: impl Fn(Vec<usize>) + 'static) {
        self.hooks.borrow_mut().open = Some(Box::new(f));
    }

    /// How the map gets the thumbnail of the photo with a uid: the app answers with
    /// [`Self::set_cover`].
    pub(crate) fn connect_want_cover(&self, f: impl Fn(&str) + 'static) {
        self.hooks.borrow_mut().want_cover = Some(Box::new(f));
    }

    /// `f` runs each time the map has come to rest somewhere else, or shows
    /// other photos.
    pub(crate) fn connect_settled(&self, f: impl Fn() + 'static) {
        self.hooks.borrow_mut().settled = Some(Box::new(f));
    }

    /// Show `points`, newest first. The view is fitted to them unless the user
    /// has already moved the map, so a refresh while they look around leaves
    /// it be, and photos that are the same change nothing at all. Returns
    /// whether [`Self::connect_settled`] will be told, which is once they are
    /// grouped.
    pub(crate) fn set_points(self: &Rc<Self>, points: Vec<MapPoint>) -> bool {
        let generation = self.generation.get().wrapping_add(1);
        self.generation.set(generation);
        if self.state.borrow().library.points == points {
            return false;
        }
        let map = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let Ok(library) = gio::spawn_blocking(move || Library::new(points)).await else {
                return;
            };
            let Some(map) = map.upgrade() else {
                return;
            };
            if map.generation.get() != generation {
                return;
            }
            {
                let mut state = map.state.borrow_mut();
                state.library = Rc::new(library);
                if !state.moved {
                    state.fitted = false;
                }
            }
            map.canvas.queue_draw();
            map.settle_soon();
        });
        true
    }

    /// Run `f` with the points the map shows.
    pub(crate) fn with_points<R>(&self, f: impl FnOnce(&[MapPoint]) -> R) -> R {
        let library = self.state.borrow().library.clone();
        f(&library.points)
    }

    /// The photos on the part of the map on screen, newest first.
    pub(crate) fn in_view(&self) -> Vec<usize> {
        let state = self.state.borrow();
        let size = self.size();
        if !state.fitted || size.0 < 1.0 || size.1 < 1.0 {
            return (0..state.library.points.len()).collect();
        }
        let (min, max) = state.view.bounds(size);
        state
            .library
            .spots
            .iter()
            .enumerate()
            .filter(|(_, at)| (min.x..=max.x).contains(&at.x) && (min.y..=max.y).contains(&at.y))
            .map(|(index, _)| index)
            .collect()
    }

    /// Go to where the photos `indices` were taken.
    pub(crate) fn show_photos(self: &Rc<Self>, indices: &[usize]) {
        let bounds = {
            let state = self.state.borrow();
            bounds_of(
                indices
                    .iter()
                    .filter_map(|&i| state.library.spots.get(i))
                    .copied(),
            )
        };
        if let Some(bounds) = bounds {
            let view = View::framing(bounds, FRAME_MARGIN, self.size());
            self.fly_to(
                View {
                    scale: view.scale.min(SPOT_SCALE),
                    ..view
                },
                FLIGHT_MS,
            );
        }
    }

    /// Go to where a photo was taken, close enough for it to have its own
    /// marker, and ring the spot.
    pub(crate) fn show_spot(self: &Rc<Self>, latitude: f64, longitude: f64) {
        let at = project(latitude, longitude);
        self.stop_flight();
        {
            let mut state = self.state.borrow_mut();
            state.view = View {
                center: at,
                scale: SPOT_SCALE,
            };
            state.pin = Some(at);
            state.fitted = true;
            state.moved = true;
        }
        self.canvas.queue_draw();
        self.settle_soon();
    }

    /// Show `texture` in the markers of photo `uid`.
    pub(crate) fn set_cover(&self, uid: &str, texture: &gdk::Texture) {
        if self.state.borrow().covers.contains_key(uid) {
            return;
        }
        let Some(cover) = square_cover(texture) else {
            return;
        };
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        state.covers.insert(uid.to_owned(), (cover, state.draws));
        for dropped in evict_covers(&mut state.covers, state.draws) {
            // Asked for again once it is back on screen.
            state.asked.remove(&dropped);
        }
        self.canvas.queue_draw();
    }

    /// Forget every photo shown: some may have been hidden.
    pub(crate) fn clear(&self) {
        self.generation.set(self.generation.get().wrapping_add(1));
        let mut state = self.state.borrow_mut();
        state.library = Rc::default();
        state.covers.clear();
        state.asked.clear();
        drop(state);
        self.canvas.queue_draw();
    }

    /// Ask again for the photos not shown yet: the requests for them were
    /// dropped.
    pub(crate) fn ask_again(&self) {
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        state.asked.retain(|uid| state.covers.contains_key(uid));
        self.canvas.queue_draw();
    }

    /// Draw OpenFreeMap's street map under the markers, keeping its tiles in
    /// `cache_dir`, or else the installed basemap.
    pub(crate) fn set_online(self: &Rc<Self>, on: bool, cache_dir: PathBuf) {
        {
            let mut state = self.state.borrow_mut();
            state.cache_dir = Some(cache_dir);
            let started = state.tiles.is_some() || state.basemap.is_none();
            if on == state.street_map && started {
                return;
            }
            state.street_map = on;
            state.tiles = None;
        }
        self.start_tiles();
        self.canvas.queue_draw();
    }

    /// Start a tile worker for the widget's current pixel density, and show
    /// the credit for what it draws.
    fn start_tiles(self: &Rc<Self>) {
        let source = {
            let state = self.state.borrow();
            match (&state.cache_dir, &state.basemap) {
                (Some(dir), _) if state.street_map => {
                    let language = gtk4::pango::Language::default().to_string();
                    let language = language.split(['-', '_']).next().unwrap_or("en").to_owned();
                    Some(Source::Online {
                        cache_dir: dir.join("map-tiles"),
                        language,
                    })
                }
                (_, Some(basemap)) => Some(Source::Offline(basemap.clone())),
                _ => None,
            }
        };
        let Some(source) = source else {
            self.credit.set_visible(false);
            return;
        };
        let online = matches!(source, Source::Online { .. });
        self.credit.set_label(&credit_text(online));
        self.credit.set_visible(true);
        let (tiles, done) = Tiles::start(source, self.canvas.scale_factor().max(1));
        let dark = adw::StyleManager::default().is_dark();
        self.state.borrow_mut().tiles = Some(TileLayer::new(tiles, online, dark));
        let worker = self.tile_worker.get().wrapping_add(1);
        self.tile_worker.set(worker);
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            while let Ok(done) = done.recv().await {
                let Some(map) = weak.upgrade() else {
                    break;
                };
                if map.tile_worker.get() != worker {
                    break;
                }
                map.tile_done(done);
            }
        });
    }

    fn tile_done(&self, done: Done) {
        let mut state = self.state.borrow_mut();
        if state
            .tiles
            .as_mut()
            .is_some_and(|tiles| tiles.finished(done))
        {
            self.canvas.queue_draw();
        }
    }

    fn wire(self: &Rc<Self>, zoom_in: &gtk4::Button, zoom_out: &gtk4::Button, fit: &gtk4::Button) {
        let weak = Rc::downgrade(self);
        zoom_in.connect_clicked(move |_| {
            if let Some(map) = weak.upgrade() {
                map.zoom_by(map.middle(), BUTTON_ZOOM_STEP);
            }
        });
        let weak = Rc::downgrade(self);
        zoom_out.connect_clicked(move |_| {
            if let Some(map) = weak.upgrade() {
                map.zoom_by(map.middle(), 1.0 / BUTTON_ZOOM_STEP);
            }
        });
        let weak = Rc::downgrade(self);
        fit.connect_clicked(move |_| {
            if let Some(map) = weak.upgrade() {
                map.show_all();
            }
        });

        let motion = gtk4::EventControllerMotion::new();
        let weak = Rc::downgrade(self);
        motion.connect_motion(move |_, x, y| {
            if let Some(map) = weak.upgrade() {
                map.state.borrow_mut().pointer = (x, y);
                let over = map.marker_at(x, y).is_some();
                map.canvas
                    .set_cursor_from_name(Some(if over { "pointer" } else { "default" }));
            }
        });
        self.canvas.add_controller(motion);

        let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
        let weak = Rc::downgrade(self);
        scroll.connect_scroll(move |_, _, dy| {
            let Some(map) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            let pointer = map.state.borrow().pointer;
            map.zoom_by(pointer, ZOOM_STEP.powf(-dy));
            glib::Propagation::Stop
        });
        self.canvas.add_controller(scroll);

        let keys = gtk4::EventControllerKey::new();
        let weak = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, modifiers| {
            let modified = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK;
            match weak.upgrade() {
                Some(map) if !modifiers.intersects(modified) && map.key(key) => {
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        self.canvas.add_controller(keys);

        self.wire_drag();

        let pinch = gtk4::GestureZoom::new();
        let weak = Rc::downgrade(self);
        pinch.connect_begin(move |_, _| {
            if let Some(map) = weak.upgrade() {
                map.stop_flight();
                let mut state = map.state.borrow_mut();
                state.pinch_origin = Some(state.view);
            }
        });
        let weak = Rc::downgrade(self);
        pinch.connect_scale_changed(move |gesture, scale| {
            let Some(map) = weak.upgrade() else {
                return;
            };
            let Some(origin) = map.state.borrow().pinch_origin else {
                return;
            };
            let at = gesture
                .bounding_box_center()
                .unwrap_or_else(|| map.middle());
            let view = map.state.borrow().view;
            map.set_view(view.zoomed(at, origin.scale * scale, map.size()));
        });
        self.canvas.add_controller(pinch);

        let weak = Rc::downgrade(self);
        self.canvas
            .connect_query_tooltip(move |_, x, y, _keyboard, tooltip| {
                let text = weak
                    .upgrade()
                    .and_then(|map| map.tooltip_at(f64::from(x), f64::from(y)));
                tooltip.set_text(text.as_deref());
                text.is_some()
            });
    }

    /// One drag gesture for both panning and clicking: a press that barely
    /// moves is a click on whatever marker it started on.
    fn wire_drag(self: &Rc<Self>) {
        let drag = gtk4::GestureDrag::new();
        let weak = Rc::downgrade(self);
        drag.connect_drag_begin(move |_, _, _| {
            if let Some(map) = weak.upgrade() {
                map.canvas.grab_focus();
                map.stop_flight();
                let mut state = map.state.borrow_mut();
                state.drag_origin = Some(state.view);
            }
        });
        let weak = Rc::downgrade(self);
        drag.connect_drag_update(move |_, dx, dy| {
            let Some(map) = weak.upgrade() else {
                return;
            };
            if dx.hypot(dy) < CLICK_SLOP {
                return;
            }
            let origin = map.state.borrow().drag_origin;
            if let Some(origin) = origin {
                map.canvas.set_cursor_from_name(Some("grabbing"));
                map.set_view(origin.dragged(dx, dy));
            }
        });
        let weak = Rc::downgrade(self);
        drag.connect_drag_end(move |gesture, dx, dy| {
            let Some(map) = weak.upgrade() else {
                return;
            };
            map.state.borrow_mut().drag_origin = None;
            map.canvas.set_cursor_from_name(Some("default"));
            if dx.hypot(dy) < CLICK_SLOP
                && let Some((x, y)) = gesture.start_point()
            {
                map.click(x, y);
            }
        });
        self.canvas.add_controller(drag);

        let double = gtk4::GestureClick::new();
        let weak = Rc::downgrade(self);
        double.connect_pressed(move |_, presses, x, y| {
            if presses == 2
                && let Some(map) = weak.upgrade()
                && map.marker_at(x, y).is_none()
            {
                map.zoom_by((x, y), BUTTON_ZOOM_STEP);
            }
        });
        self.canvas.add_controller(double);
    }

    /// Act on a key pressed while the map has the focus.
    fn key(self: &Rc<Self>, key: gdk::Key) -> bool {
        let (width, height) = self.size();
        match key {
            gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => {
                self.zoom_by(self.middle(), BUTTON_ZOOM_STEP);
            }
            gdk::Key::minus | gdk::Key::KP_Subtract => {
                self.zoom_by(self.middle(), 1.0 / BUTTON_ZOOM_STEP);
            }
            gdk::Key::_0 | gdk::Key::KP_0 | gdk::Key::Home => self.show_all(),
            gdk::Key::Left => self.pan_by(width * PAN_STEP, 0.0),
            gdk::Key::Right => self.pan_by(-width * PAN_STEP, 0.0),
            gdk::Key::Up => self.pan_by(0.0, height * PAN_STEP),
            gdk::Key::Down => self.pan_by(0.0, -height * PAN_STEP),
            _ => return false,
        }
        true
    }

    fn size(&self) -> Size {
        (
            f64::from(self.canvas.width()),
            f64::from(self.canvas.height()),
        )
    }

    fn middle(&self) -> (f64, f64) {
        let (width, height) = self.size();
        (width / 2.0, height / 2.0)
    }

    /// The least and the greatest scale: the whole world as wide as the
    /// widget, and the closest the map underneath has something to show for.
    fn scales(&self) -> (f64, f64) {
        let (width, height) = self.size();
        let min = width.max(height).max(1.0);
        let zoom = match self.state.borrow().tiles.as_ref() {
            Some(tiles) if tiles.online => ONLINE_MAX_ZOOM,
            _ => MAX_ZOOM,
        };
        (min, min * zoom)
    }

    /// Show `view` at once, because the user moves the map by hand.
    fn set_view(self: &Rc<Self>, view: View) {
        let view = view.clamped(self.size(), self.scales());
        {
            let mut state = self.state.borrow_mut();
            state.view = view;
            state.moved = true;
        }
        self.canvas.queue_draw();
        self.settle_soon();
    }

    /// Move to `view` in `ms`, from wherever the map is now.
    fn fly_to(self: &Rc<Self>, view: View, ms: u32) {
        self.stop_flight();
        let to = view.clamped(self.size(), self.scales());
        let from = {
            let mut state = self.state.borrow_mut();
            state.moved = true;
            state.fitted = true;
            state.target = Some(to);
            state.view
        };
        let weak = Rc::downgrade(self);
        let frame = adw::CallbackAnimationTarget::new(move |t| {
            if let Some(map) = weak.upgrade() {
                map.state.borrow_mut().view = from.towards(to, t);
                map.canvas.queue_draw();
            }
        });
        let flight = adw::TimedAnimation::builder()
            .widget(&self.canvas)
            .value_from(0.0)
            .value_to(1.0)
            .duration(ms)
            .easing(adw::Easing::EaseOutCubic)
            .target(&frame)
            .build();
        let weak = Rc::downgrade(self);
        flight.connect_done(move |_| {
            if let Some(map) = weak.upgrade() {
                map.state.borrow_mut().target = None;
                map.canvas.queue_draw();
                map.settle_soon();
            }
        });
        flight.play();
        self.flight.replace(Some(flight));
    }

    /// Leave the map where a running animation has got to.
    fn stop_flight(&self) {
        if let Some(flight) = self.flight.take() {
            flight.pause();
        }
        self.state.borrow_mut().target = None;
    }

    /// Zoom by `factor`, keeping what is under `at` where it is. Steps that
    /// come while one still plays add up.
    fn zoom_by(self: &Rc<Self>, at: (f64, f64), factor: f64) {
        let from = {
            let state = self.state.borrow();
            state.target.unwrap_or(state.view)
        };
        let (min, max) = self.scales();
        let scale = (from.scale * factor).clamp(min, max);
        self.fly_to(from.zoomed(at, scale, self.size()), STEP_MS);
    }

    fn pan_by(self: &Rc<Self>, dx: f64, dy: f64) {
        let from = {
            let state = self.state.borrow();
            state.target.unwrap_or(state.view)
        };
        self.fly_to(from.dragged(dx, dy), STEP_MS);
    }

    /// The view of every photo, or the whole world when there are none.
    fn overview(&self) -> View {
        let (min, _) = self.scales();
        let bounds = bounds_of(self.state.borrow().library.spots.iter().copied());
        match bounds {
            Some(bounds) => {
                let view = View::framing(bounds, FRAME_MARGIN, self.size());
                View {
                    scale: view.scale.clamp(min, min * FIT_MAX_ZOOM),
                    ..view
                }
            }
            None => View::world(min),
        }
    }

    fn show_all(self: &Rc<Self>) {
        self.state.borrow_mut().pin = None;
        self.fly_to(self.overview(), FLIGHT_MS);
        // Photos that arrive from now on may move the map again.
        self.state.borrow_mut().moved = false;
    }

    /// Tell the page what is on the map, once it has come to rest.
    fn settle_soon(self: &Rc<Self>) {
        if let Some(waiting) = self.settling.take() {
            waiting.remove();
        }
        let weak = Rc::downgrade(self);
        let source = glib::timeout_add_local_once(SETTLE, move || {
            let Some(map) = weak.upgrade() else {
                return;
            };
            map.settling.take();
            if let Some(settled) = map.hooks.borrow().settled.as_ref() {
                settled();
            }
        });
        self.settling.replace(Some(source));
    }

    fn paint(self: &Rc<Self>, snapshot: &gtk4::Snapshot) {
        let size = self.size();
        if size.0 < 1.0 || size.1 < 1.0 {
            return;
        }
        if !self.state.borrow().fitted {
            let view = self.overview();
            let mut state = self.state.borrow_mut();
            state.view = view.clamped(size, (1.0, f64::MAX));
            state.fitted = true;
        }
        // Tiles made for another pixel density would come out blurred.
        let device = self.canvas.scale_factor().max(1);
        let restart = self
            .state
            .borrow()
            .tiles
            .as_ref()
            .is_some_and(|tiles| tiles.device_scale() != device);
        if restart {
            self.state.borrow_mut().tiles = None;
            self.start_tiles();
        }

        // The widget may have changed its size since the view was set.
        let scales = self.scales();
        let dark = adw::StyleManager::default().is_dark();
        let colors = tiles::palette(dark);
        let accent = self.canvas.color();
        let mut wanted = Vec::new();
        {
            let mut state = self.state.borrow_mut();
            let state = &mut *state;
            state.view = state.view.clamped(size, scales);
            let view = state.view;
            state.draws += 1;

            snapshot.append_color(&color(colors.water), &rect(0.0, 0.0, size.0, size.1));
            // Tiles covering the whole view hide the outline: tracing every
            // coast and border under them would be wasted on each frame.
            let covered = state
                .tiles
                .as_ref()
                .is_some_and(|tiles| tiles.covers(view, size, dark));
            if !covered {
                paint_outline(snapshot, view, size, colors);
            }
            let markers = visible_markers(&state.library.index, view, size);
            if let Some(tiles) = state.tiles.as_mut() {
                tiles.paint(snapshot, view, size, dark);
                let taken = Taken {
                    markers: markers
                        .iter()
                        .map(|(m, (x, y))| (*x, *y, m.radius()))
                        .collect(),
                    boxes: [self.credit.upcast_ref(), self.buttons.upcast_ref()]
                        .into_iter()
                        .filter(|w: &&gtk4::Widget| w.is_visible())
                        .filter_map(|w| w.compute_bounds(&self.canvas))
                        .map(|b| {
                            let [x, y, w, h] = [b.x(), b.y(), b.width(), b.height()].map(f64::from);
                            (x, y, w, h)
                        })
                        .collect(),
                };
                tiles.paint_names(snapshot, &self.canvas, &taken, view, size, colors);
            }
            if let Some(pin) = state.pin {
                paint_pin(snapshot, view.to_screen(pin, size), accent);
            }
            // The largest come first, so a small marker stays on top.
            for (marker, at) in &markers {
                let Some(point) = state.library.points.get(marker.cover as usize) else {
                    continue;
                };
                let cover = state.covers.get_mut(&point.uid).map(|(cover, drawn)| {
                    *drawn = state.draws;
                    &*cover
                });
                // Nothing for the markers a flight only passes.
                if cover.is_none()
                    && state.target.is_none()
                    && state.asked.insert(point.uid.clone())
                {
                    wanted.push(point.uid.clone());
                }
                paint_marker(snapshot, &self.canvas, marker, *at, cover, accent);
            }
        }
        if self.canvas.has_visible_focus() {
            let frame =
                gsk::RoundedRect::from_rect(rect(1.0, 1.0, size.0 - 2.0, size.1 - 2.0), 0.0);
            snapshot.append_border(&frame, &[2.0; 4], &[accent; 4]);
        }
        if !wanted.is_empty() {
            // Not from inside the draw: an answer may come back at once.
            let weak = Rc::downgrade(self);
            glib::idle_add_local_once(move || {
                if let Some(map) = weak.upgrade()
                    && let Some(want) = map.hooks.borrow().want_cover.as_ref()
                {
                    wanted.iter().for_each(|uid| want(uid));
                }
            });
        }
    }

    /// The marker under `(x, y)`, the topmost first.
    fn marker_at(&self, x: f64, y: f64) -> Option<Marker> {
        let state = self.state.borrow();
        visible_markers(&state.library.index, state.view, self.size())
            .into_iter()
            .rev()
            .find(|(marker, (mx, my))| (mx - x).hypot(my - y) <= marker.radius())
            .map(|(marker, _)| marker)
    }

    fn click(self: &Rc<Self>, x: f64, y: f64) {
        let Some(marker) = self.marker_at(x, y) else {
            return;
        };
        let library = self.state.borrow().library.clone();
        let (_, max) = self.scales();
        // A marker of several photos goes closer until they part. Photos
        // taken on one spot, or too close for this map, open together.
        if marker.photos() > 1
            && let Some(parts) = library.index.parts_at(&marker)
            && parts <= max
        {
            let framed = View::framing((marker.min, marker.max), FRAME_MARGIN, self.size());
            let scale = framed.scale.max(parts);
            self.fly_to(View { scale, ..framed }, FLIGHT_MS);
            return;
        }
        let photos = library.index.photos(&marker);
        if let Some(open) = self.hooks.borrow().open.as_ref() {
            open(photos.into_iter().map(|i| i as usize).collect());
        }
    }

    /// The town and the date for a photo, or the count over the first few
    /// towns for a marker of several.
    fn tooltip_at(&self, x: f64, y: f64) -> Option<String> {
        let marker = self.marker_at(x, y)?;
        let library = self.state.borrow().library.clone();
        let points: Vec<&MapPoint> = library
            .index
            .photos(&marker)
            .into_iter()
            .filter_map(|i| library.points.get(i as usize))
            .collect();
        let mut towns: Vec<(&str, usize)> = Vec::new();
        for point in &points {
            let Some(city) = point.place_id.and_then(pdfs_core::places::city) else {
                continue;
            };
            match towns.iter_mut().find(|(name, _)| *name == city.name) {
                Some((_, count)) => *count += 1,
                None => towns.push((city.name, 1)),
            }
        }
        let mut lines = Vec::new();
        if let [only] = points[..] {
            lines.extend(towns.first().map(|(name, _)| (*name).to_owned()));
            lines.push(format_capture_time(only.capture_time));
            return Some(lines.join("\n"));
        }
        towns.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        lines.push(ngettext_f(
            "{n} photo",
            "{n} photos",
            points.len() as u64,
            &[],
        ));
        lines.extend(
            towns
                .iter()
                .take(TOOLTIP_NAMES)
                .map(|(name, _)| (*name).to_owned()),
        );
        if towns.len() > TOOLTIP_NAMES {
            lines.push("…".to_owned());
        }
        Some(lines.join("\n"))
    }
}

/// The markers that reach onto the screen, with where they are on it.
fn visible_markers(index: &MarkerIndex, view: View, size: Size) -> Vec<(Marker, (f64, f64))> {
    index
        .at_scale(view.scale)
        .map(|marker| (*marker, view.to_screen(marker.at, size)))
        .filter(|(marker, (x, y))| {
            let reach = marker.radius() + 2.0;
            *x > -reach && *y > -reach && *x < size.0 + reach && *y < size.1 + reach
        })
        .collect()
}

/// A ring in the accent colour around a spot, wide enough to show around a
/// single photo's marker drawn over it.
fn paint_pin(snapshot: &gtk4::Snapshot, (x, y): (f64, f64), accent: gdk::RGBA) {
    let r = bubble_radius(1) + 8.0;
    let ring = circle(x, y, r);
    snapshot.push_rounded_clip(&ring);
    snapshot.append_color(
        &accent.with_alpha(0.35),
        &rect(x - r, y - r, 2.0 * r, 2.0 * r),
    );
    snapshot.pop();
    snapshot.append_border(&ring, &[3.0; 4], &[accent; 4]);
}

/// One marker: its newest photo in a ringed circle, with a badge counting the
/// photos when it stands for more than one, or a disc in the accent colour
/// with the count until the photo is there.
fn paint_marker(
    snapshot: &gtk4::Snapshot,
    canvas: &Canvas,
    marker: &Marker,
    (x, y): (f64, f64),
    cover: Option<&gdk::Texture>,
    accent: gdk::RGBA,
) {
    let r = marker.radius();
    let disc = circle(x, y, r);
    let area = rect(x - r, y - r, 2.0 * r, 2.0 * r);
    snapshot.append_outset_shadow(
        &disc,
        &gdk::RGBA::new(0.0, 0.0, 0.0, 0.35),
        0.0,
        1.0,
        0.5,
        4.0,
    );
    snapshot.push_rounded_clip(&disc);
    match cover {
        Some(cover) => {
            snapshot.append_scaled_texture(cover, gsk::ScalingFilter::Trilinear, &area);
        }
        None => snapshot.append_color(&accent, &area),
    }
    snapshot.pop();
    snapshot.append_border(&disc, &[2.0; 4], &[gdk::RGBA::WHITE; 4]);
    // One photo needs no count; it shows once its thumbnail is there.
    if marker.photos() < 2 {
        return;
    }

    let layout = canvas.create_pango_layout(Some(&compact_count(marker.photos())));
    let mut font = layout.context().font_description().unwrap_or_default();
    font.set_weight(gtk4::pango::Weight::Bold);
    font.set_absolute_size(
        if cover.is_some() { 11.0 } else { 13.0 } * f64::from(gtk4::pango::SCALE),
    );
    layout.set_font_description(Some(&font));
    let (_, extents) = layout.pixel_extents();
    let (w, h) = (f64::from(extents.width()), f64::from(extents.height()));
    let (mut cx, mut cy) = (x, y);
    if cover.is_some() {
        (cx, cy) = (x + r * 0.7, y - r * 0.7);
        let high = h + 2.0;
        let wide = (w + 10.0).max(high);
        let pill = rect(cx - wide / 2.0, cy - high / 2.0, wide, high);
        let badge = gsk::RoundedRect::from_rect(pill, (high / 2.0) as f32);
        snapshot.push_rounded_clip(&badge);
        snapshot.append_color(&accent, &pill);
        snapshot.pop();
        snapshot.append_border(&badge, &[1.5; 4], &[gdk::RGBA::WHITE; 4]);
    }
    snapshot.save();
    snapshot.translate(&graphene::Point::new(
        (cx - w / 2.0) as f32,
        (cy - h / 2.0) as f32,
    ));
    snapshot.append_layout(&layout, &gdk::RGBA::WHITE);
    snapshot.restore();
}

fn circle(x: f64, y: f64, r: f64) -> gsk::RoundedRect {
    gsk::RoundedRect::from_rect(rect(x - r, y - r, 2.0 * r, 2.0 * r), r as f32)
}

/// Drop the photo covers drawn longest ago, down to [`COVER_CACHE`], never
/// one drawn in the current draw. Returns the uids dropped.
fn evict_covers<T>(covers: &mut HashMap<String, (T, u64)>, draw: u64) -> Vec<String> {
    if covers.len() <= COVER_CACHE {
        return Vec::new();
    }
    let mut ages: Vec<(u64, &String)> = covers
        .iter()
        .filter(|(_, (_, drawn))| *drawn < draw)
        .map(|(uid, (_, drawn))| (*drawn, uid))
        .collect();
    ages.sort_unstable_by_key(|(drawn, _)| *drawn);
    let excess = covers.len() - COVER_CACHE;
    let dropped: Vec<String> = ages
        .into_iter()
        .take(excess)
        .map(|(_, uid)| uid.clone())
        .collect();
    for uid in &dropped {
        covers.remove(uid);
    }
    dropped
}

/// `texture` cut to a centred square of [`COVER_PX`]. The thumbnail it comes
/// from is many times that, and a thousand of them would fill the memory.
fn square_cover(texture: &gdk::Texture) -> Option<gdk::Texture> {
    let (width, height) = (texture.width(), texture.height());
    if width < 1 || height < 1 {
        return None;
    }
    // GDK's default download format is cairo's ARGB32: premultiplied, in
    // native byte order.
    let stride = width as usize * 4;
    let mut pixels = vec![0u8; stride * height as usize];
    texture.download(&mut pixels, stride);
    let full = cairo::ImageSurface::create_for_data(
        pixels,
        cairo::Format::ARgb32,
        width,
        height,
        stride as i32,
    )
    .ok()?;
    let mut cover = cairo::ImageSurface::create(cairo::Format::ARgb32, COVER_PX, COVER_PX).ok()?;
    {
        let cr = cairo::Context::new(&cover).ok()?;
        let side = f64::from(width.min(height));
        let scale = f64::from(COVER_PX) / side;
        cr.scale(scale, scale);
        cr.set_source_surface(
            &full,
            -(f64::from(width) - side) / 2.0,
            -(f64::from(height) - side) / 2.0,
        )
        .ok()?;
        cr.source().set_filter(cairo::Filter::Good);
        cr.paint().ok()?;
    }
    cover.flush();
    let stride = cover.stride() as usize;
    let bytes = glib::Bytes::from_owned(cover.data().ok()?.to_vec());
    let cover = gdk::MemoryTexture::new(COVER_PX, COVER_PX, tiles::CAIRO_FORMAT, &bytes, stride);
    Some(cover.upcast())
}

/// The credit for the map's tiles, as Pango markup.
fn credit_text(online: bool) -> String {
    let link = |url: &str, name: &str| format!("<a href=\"{url}\">{name}</a>");
    if online {
        gettext_f(
            // Translators: the credit on the street map. {openfreemap},
            // {openmaptiles} and {openstreetmap} are the linked names of
            // the projects, which stay as they are.
            "{openfreemap} © {openmaptiles} Data from {openstreetmap}",
            &[
                (
                    "openfreemap",
                    &link("https://openfreemap.org", "OpenFreeMap"),
                ),
                (
                    "openmaptiles",
                    &link("https://www.openmaptiles.org/", "OpenMapTiles"),
                ),
                (
                    "openstreetmap",
                    &link("https://www.openstreetmap.org/copyright", "OpenStreetMap"),
                ),
            ],
        )
    } else {
        gettext_f(
            // Translators: the credit on the offline map. {naturalearth} and
            // {geonames} are the linked names of the projects, which stay as
            // they are.
            "Map data © {naturalearth} (public domain) and {geonames} (CC BY 4.0)",
            &[
                (
                    "naturalearth",
                    &link("https://www.naturalearthdata.com/", "Natural Earth"),
                ),
                ("geonames", &link("https://www.geonames.org/", "GeoNames")),
            ],
        )
    }
}

fn map_button(icon: &str, tooltip: &str) -> gtk4::Button {
    let button = gtk4::Button::from_icon_name(icon);
    button.set_tooltip_text(Some(tooltip));
    button.add_css_class("osd");
    button
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(uid: &str, latitude: f64, longitude: f64) -> MapPoint {
        MapPoint {
            uid: uid.into(),
            capture_time: 0,
            latitude,
            longitude,
            place_id: None,
        }
    }

    #[test]
    fn covers_past_the_cap_drop_the_stalest() {
        let mut covers: HashMap<String, ((), u64)> = (0..COVER_CACHE as u64 + 3)
            .map(|n| (format!("p{n}"), ((), n)))
            .collect();
        let mut dropped = evict_covers(&mut covers, COVER_CACHE as u64 + 3);
        dropped.sort();
        assert_eq!(dropped, ["p0", "p1", "p2"]);
        assert_eq!(covers.len(), COVER_CACHE);
    }

    #[test]
    fn covers_drawn_this_frame_are_kept_even_past_the_cap() {
        let mut covers: HashMap<String, ((), u64)> = (0..COVER_CACHE + 2)
            .map(|n| (format!("p{n}"), ((), 7)))
            .collect();
        assert!(evict_covers(&mut covers, 7).is_empty());
        assert_eq!(covers.len(), COVER_CACHE + 2);
    }

    /// Dragging the map must not regroup what stays on it.
    #[test]
    fn markers_keep_their_photos_while_the_map_is_dragged() {
        let library = Library::new(
            (0..400)
                .map(|i| {
                    let f = f64::from(i);
                    point(
                        &format!("p{i}"),
                        50.0 + f.sin() * 4.0,
                        10.0 + (f * 0.7).cos() * 6.0,
                    )
                })
                .collect(),
        );
        let size = (800.0, 600.0);
        let view = View {
            center: project(50.0, 10.0),
            scale: 12_000.0,
        };
        let before = visible_markers(&library.index, view, size);
        let after = visible_markers(&library.index, view.dragged(150.0, 40.0), size);
        let stayed = before
            .iter()
            .filter(|(_, (x, y))| {
                (0.0..size.0).contains(&(x + 150.0)) && (0.0..size.1).contains(&(y + 40.0))
            })
            .count();
        assert!(stayed > 5);
        let kept = before
            .iter()
            .filter(|(marker, _)| after.iter().any(|(other, _)| other == marker))
            .count();
        assert!(kept >= stayed);
    }
}

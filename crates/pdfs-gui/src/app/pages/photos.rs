use crate::*;

pub(crate) struct GalleryState {
    // Photos (gallery) page.
    /// Every photo loaded so far, newest first — the order the lightbox's
    /// prev/next walks. The visible day sections are derived from this.
    pub(crate) model: gio::ListStore,
    /// The Photos ListView's own model: one item per *rendered row* — a day
    /// heading, or one row of that day's tile grid — rebuilt from
    /// [`Self::model`] by [`repaint_gallery`]. Rows rather than whole days
    /// because the ListView only realises what is on screen, and a day holding
    /// 1,600 photos (a Takeout import lands one) would otherwise be 1,600
    /// widgets built in a single bind.
    pub(crate) groups: gio::ListStore,
    pub(crate) row_by_photo: RefCell<HashMap<String, (u32, i64)>>,
    pub(crate) rendered_layout: Cell<Option<(i32, i32, bool)>>,
    pub(crate) rendered_photos: Cell<u32>,
    pub(crate) align_tick: RefCell<Option<gtk4::TickCallbackId>>,
    /// Target row height in px, retuned by Ctrl+scroll / Ctrl+± (see
    /// [`zoom_gallery`]). Each row is filled with photos at their own aspect
    /// ratios and then scaled to the content width, so this is the height a row
    /// lands near rather than the height it gets (see [`justify_rows`]).
    pub(crate) row_height: Cell<i32>,
    /// Swaps the Photos content area between the timeline, its status page, and
    /// the Albums grid.
    pub(crate) content: gtk4::Stack,
    pub(crate) status: adw::StatusPage,
    pub(crate) retry: gtk4::Button,
    /// Spins under the timeline while the next page is loading.
    pub(crate) pager: Spinner,
    /// The month scrubber over the timeline's right edge, and the months it
    /// spans (newest first).
    pub(crate) scrubber: Scrubber,
    pub(crate) months: RefCell<Vec<PhotoMonth>>,
    pub(crate) months_loading: Cell<bool>,
    pub(crate) months_pending: Cell<bool>,
    pub(crate) changes_pending: Cell<bool>,
    pub(crate) viewer: RefCell<std::rc::Weak<Viewer>>,
    /// The pending jump the scrubber debounces to.
    pub(crate) scrub_source: RefCell<Option<glib::SourceId>>,
    /// A scrubber jump in progress: the end of the month it is headed for.
    /// Pages keep loading until a photo older than this is in the model.
    pub(crate) jump: Cell<Option<i64>>,
    /// Makes the next page [`JUMP_PAGE`] long, for a jump that has far to go.
    pub(crate) burst: Cell<bool>,
    /// Says a Google Photos import is running, with a way to its page.
    pub(crate) import_banner: adw::Banner,
    /// The bar that counts uploads from this computer through, under the
    /// header while any run.
    pub(crate) upload_bar: UploadBar,
    pub(crate) upload: adw::SplitButton,
    /// Upload / Import offered on the *empty timeline* status page, so a fresh
    /// account is a place to start rather than a dead end. Hidden on every other
    /// status: a load error is not the moment to offer an upload.
    pub(crate) empty_actions: gtk4::Box,
    /// "Photos", or the album's name while one is open.
    /// "1,204 photos" as its subtitle.
    pub(crate) title: adw::WindowTitle,
    /// The album grid, and the stack that swaps it for its own status page.
    pub(crate) albums: gtk4::FlowBox,
    pub(crate) albums_stack: gtk4::Stack,
    pub(crate) albums_status: adw::StatusPage,
    /// The Timeline/Albums/Places switcher (see [`VIEW_TIMELINE`] and its
    /// siblings) — hidden while an album is open, where the back button leads
    /// instead.
    pub(crate) view_switch: ToggleGroup,
    /// True while the album listing is in flight, so a re-entry into the Albums
    /// view can't stack requests.
    pub(crate) albums_loading: Cell<bool>,
    /// The Places view: the map and the list of towns beside it.
    pub(crate) places: Rc<PlacesPage>,
    /// The photos opened from the map, paged by [`load_gallery`] like an album.
    pub(crate) place: RefCell<Option<Rc<PlaceScope>>>,
    /// Photos the map waits for a thumbnail of. No picture on screen stands
    /// for them, so [`Self::thumb_wanted`] cannot.
    pub(crate) map_covers: RefCell<HashSet<String>>,
    /// The album currently open, or `None` when the timeline is showing. Set by
    /// [`open_album`]; read by [`load_gallery`], which pages that album instead
    /// of the timeline while it is set.
    pub(crate) album: RefCell<Option<AlbumInfo>>,
    /// Leaves an open album for the grid it was opened from. Visible only while
    /// an album is open.
    pub(crate) back: gtk4::Button,
    /// Set when an album replaced the timeline in [`Self::model`], so going
    /// back to the timeline has to reload it; otherwise the timeline is shown
    /// as it was left, scroll position included.
    pub(crate) timeline_stale: Cell<bool>,
    /// The albums the grid shows, as last listed.
    pub(crate) album_list: RefCell<Vec<AlbumInfo>>,
    /// The kind toggles and the date jump, hidden while an album is open — an
    /// album page is served whole, not filtered.
    pub(crate) filters: gtk4::Box,
    /// Which tab (Photos / Videos / Raw) the timeline is filtered to, or `None`
    /// for All. Read by [`load_gallery`] and set by the filter toggles.
    pub(crate) kind: Cell<Option<PhotoKind>>,
    /// The filter toggles, index-aligned with [`kind_for_tab`], kept so their
    /// labels can carry live per-kind counts.
    pub(crate) tabs: ToggleGroup,
    /// Whole-timeline `(photos, videos, raw)` counts from the last page that
    /// carried them, so the subtitle can say how big the library *is* rather
    /// than how much of it has been paged in.
    pub(crate) counts: Cell<Option<(usize, usize, usize)>>,
    /// The Filters button, the count badge on it, and the popover's "Clear
    /// filters" button.
    pub(crate) filter_btn: gtk4::MenuButton,
    pub(crate) filter_count: gtk4::Label,
    pub(crate) clear_filters: gtk4::Button,
    /// The month row of the Filters popover ("All dates" then a month per
    /// timeline entry), and the `[from, to)` window each of its rows selects
    /// (index-aligned; `None` is "All dates"). Selecting a row loads that month
    /// via [`load_gallery`].
    pub(crate) dates: adw::ComboRow,
    pub(crate) date_ranges: RefCell<Vec<Option<(i64, i64)>>>,
    /// The capture-time window the timeline is currently filtered to, or `None`
    /// for the whole span. Read by [`load_gallery`], set by the date dropdown.
    pub(crate) range: Cell<Option<(i64, i64)>>,
    /// The favorites switch, and whether it is on. When on, the timeline is
    /// restricted to photos carrying Proton's `Favorite` tag.
    pub(crate) favorites_row: adw::SwitchRow,
    pub(crate) favorites: Cell<bool>,
    /// The album filter switch, and whether it is on. When on, the timeline is
    /// restricted to photos no album of ours holds yet.
    pub(crate) not_in_album_row: adw::SwitchRow,
    pub(crate) not_in_album: Cell<bool>,
    /// The "On this day" strip, the box holding its cards, and whether there
    /// is anything to show in it. The strip is the timeline's first row (see
    /// [`GalleryRow::Memories`]), so it scrolls away with the grid.
    pub(crate) memories: gtk4::Box,
    pub(crate) memory_cards: gtk4::Box,
    pub(crate) has_memories: Cell<bool>,
    /// Set while the date dropdown is being repopulated, so resetting its model
    /// doesn't fire the selection handler and kick off a spurious reload.
    pub(crate) date_suppress: Cell<bool>,
    /// A fresh load was asked for while a page was still loading.
    pub(crate) reload_pending: Cell<bool>,
    /// True while a timeline page is in flight, so the scroll-to-the-end paging
    /// can't fire a second request for the page already coming.
    pub(crate) loading: Cell<bool>,
    /// Whether the last page came back full, so there may be more to load.
    pub(crate) has_more: Cell<bool>,
    /// Whether the account has a photo library. Until the daemon says it has
    /// none, assume it does, so Upload is not greyed out while the page loads.
    pub(crate) library: Cell<bool>,
    /// Run once the page in flight has landed in [`Self::model`] — how the
    /// lightbox steps past the last loaded photo.
    pub(crate) page_waiters: RefCell<Vec<Box<dyn FnOnce()>>>,
    /// Content width the grid is currently laid out to. Updated when the
    /// ListView is resized, which re-flows the visible sections.
    pub(crate) width: Cell<i32>,
    /// Decoded thumbnails by photo uid, the least recently used evicted once
    /// their pixels pass [`TEXTURE_CACHE_BYTES`]. Scrolling back over a day
    /// therefore repaints from memory instead of re-decoding from disk.
    pub(crate) photo_tex: RefCell<Lru<String, gtk4::gdk::Texture>>,
    /// Photos the daemon reported as having no thumbnail at all, so a tile that
    /// can never be filled isn't requested again on every scroll past it.
    pub(crate) photo_nothumb: RefCell<HashSet<String>>,
    /// Pictures on screen still waiting for their thumbnail, by uid. Populated
    /// as they are bound, drained as batches land, cleared on unbind — so a
    /// batch only ever paints a widget that is still showing that photo. One
    /// photo can be waited for twice: by its tile and by the lightbox's strip.
    pub(crate) thumb_wanted: RefCell<HashMap<String, Vec<gtk4::Picture>>>,
    /// Uids queued for the next [`Request::PhotoThumbs`] batch, and whether a
    /// batch is already in flight (only one at a time, so a long scroll can't
    /// stack requests on the daemon).
    pub(crate) thumb_queue: RefCell<VecDeque<String>>,
    /// Which way the timeline was last scrolled: `true` for downwards, the
    /// direction [`prefetch_thumbs`] warms tiles in. Photos are read newest
    /// first, so downwards is the common case and the default.
    pub(crate) scrolling_down: Cell<bool>,
    /// The scroll offset the direction was last decided at.
    pub(crate) scroll_offset: Cell<f64>,
    pub(crate) thumb_inflight: RefCell<HashSet<String>>,
    pub(crate) thumb_generation: Cell<u64>,
    /// Counts the listings [`Self::model`] has held: another album, place or
    /// filter, or the same one read again.
    pub(crate) listing: Cell<u64>,
    /// Thumbnails on disk waiting to be turned into textures, as `(uid, path)`.
    /// [`schedule_decode`] decodes them on worker threads a few at a time, so
    /// the scroll never waits on a JPEG decoder. [`Self::decode_idle`] is the
    /// "decoder already running" guard, and [`Self::decode_inflight`] the uids
    /// being decoded right now, so a tile rebound meanwhile doesn't queue its
    /// photo a second time.
    pub(crate) decode_queue: RefCell<VecDeque<(String, String)>>,
    pub(crate) decode_idle: Cell<bool>,
    pub(crate) decode_inflight: RefCell<HashSet<String>>,
    /// Pending debounce timers for the thumbnail queue flush and the section
    /// re-flow, replaced on each new trigger so only the last one fires.
    pub(crate) thumb_source: RefCell<Option<glib::SourceId>>,
    pub(crate) relayout_source: RefCell<Option<glib::SourceId>>,
    /// The rows currently realised by the ListView, as row index -> the uid of
    /// its first photo (absent for a heading row) and the row's widget. A
    /// resize or a zoom step changes how many tiles fit per row, so the row
    /// model has to be rebuilt — this is what lets the rebuild put the user
    /// back where they were. The ListView realises rows beyond both edges of
    /// the viewport, so the widget is what tells which of them is on screen.
    pub(crate) bound: RefCell<BTreeMap<u32, BoundRow>>,
    pub(crate) visible_tiles_pending: Cell<u32>,
    /// The tile widgets each row box has built, rebound to new photos as the
    /// ListView recycles the row rather than built afresh on every bind.
    pub(crate) tile_pools: RefCell<HashMap<gtk4::Box, Vec<TileWidget>>>,
    /// The ListView itself, so a rebuild can scroll back to the row the user was
    /// looking at.
    pub(crate) list: gtk4::ListView,
    /// True while the grid is picking photos rather than opening them. A tile
    /// then toggles instead of activating, and shows a checkbox.
    pub(crate) selecting: Cell<bool>,
    /// The photos picked so far, by uid.
    pub(crate) selected: RefCell<HashSet<String>>,
    /// The photo last picked or unpicked by a click, which a Shift+click
    /// selects a range from.
    pub(crate) select_anchor: RefCell<Option<String>>,
    /// The Select button, and what selection mode shows instead of the
    /// page's own header and actions.
    pub(crate) select_btn: gtk4::Button,
    pub(crate) selection: SelectionBar,
    /// The header's page menu and the Upload button's face, which drops its
    /// label in a narrow window.
    pub(crate) more: gtk4::MenuButton,
    /// The header's end slot for an open Drive gallery's own buttons (Add
    /// This Folder, Unlock, options), filled by the Drive gallery browser.
    pub(crate) gallery_actions: gtk4::Box,
    pub(crate) upload_face: adw::ButtonContent,
    /// The section the top of the timeline is in, floating over the grid
    /// once its own heading has scrolled away.
    pub(crate) float_heading: gtk4::Revealer,
    pub(crate) float_label: gtk4::Label,
    /// Crop every photo to a square tile (the page menu's "Square Tiles").
    pub(crate) square: Cell<bool>,
    /// The pending save of the zoom level, debounced: a Ctrl+scroll is a
    /// flood of steps and only where it stops is worth writing.
    pub(crate) zoom_save: RefCell<Option<glib::SourceId>>,
}

/// Selection mode's controls: the header's "N selected" title and Cancel, and
/// the action bar along the bottom of the page.
#[derive(Clone)]
pub(crate) struct SelectionBar {
    pub(crate) bar: gtk4::ActionBar,
    pub(crate) title: adw::WindowTitle,
    pub(crate) cancel: gtk4::Button,
    pub(crate) favorite: gtk4::Button,
    pub(crate) album: gtk4::Button,
    pub(crate) remove: gtk4::Button,
    pub(crate) save: gtk4::Button,
    pub(crate) trash: gtk4::Button,
}

impl GalleryState {
    /// Whether the gallery shows an album or a place rather than the timeline.
    /// Neither is filtered or dated, so the timeline's extras stay away.
    pub(crate) fn in_collection(&self) -> bool {
        self.album.borrow().is_some() || self.place.borrow().is_some()
    }

    /// The model holds, or waits for, a listing Drive was just asked for.
    pub(crate) fn new_listing(&self) {
        self.listing.set(self.listing.get().wrapping_add(1));
    }

    /// Have `picture` painted with the thumbnail of `uid` once it lands.
    pub(crate) fn await_thumb(&self, uid: &str, picture: &gtk4::Picture) {
        let mut wanted = self.thumb_wanted.borrow_mut();
        let waiting = wanted.entry(uid.to_string()).or_default();
        if !waiting.contains(picture) {
            waiting.push(picture.clone());
        }
    }

    /// Stop waiting for `uid` in the pictures `drop` picks, because they show
    /// another photo now.
    pub(crate) fn release_thumb(&self, uid: &str, drop: impl Fn(&gtk4::Picture) -> bool) {
        let mut wanted = self.thumb_wanted.borrow_mut();
        if let Some(waiting) = wanted.get_mut(uid) {
            waiting.retain(|picture| !drop(picture));
            if waiting.is_empty() {
                wanted.remove(uid);
            }
        }
    }
}

/// How many photos to pull per [`Request::PhotosTimeline`] page.
pub(crate) const PHOTOS_PAGE: usize = 200;

/// Page length while a scrubber jump is loading its way to a month — the
/// daemon's cap on one reply.
pub(crate) const JUMP_PAGE: usize = 1000;

/// How long the scrubber has to rest on a month before the timeline jumps.
const SCRUB_DEBOUNCE: Duration = Duration::from_millis(150);

/// Gallery tile size in px: the zoom range, its default, and the step one
/// Ctrl+scroll notch (or Ctrl+±) moves it by. The columns are stretched to
/// span the content width, so this is the *target* a tile lands near rather
/// than the size it ends up with (see [`plan_grid`]).
pub(crate) const ROW_MIN: i32 = 60;

pub(crate) const ROW_MAX: i32 = 340;

pub(crate) const ROW_DEFAULT: i32 = 180;

pub(crate) const ROW_STEP: i32 = 30;

/// Tile sizes at which the timeline stops heading each day and heads each
/// month instead, then each year. Only big tiles get a heading per day: a day
/// rarely holds a row of photos, and a heading plus a short row per day would
/// leave most of a wide window empty.
pub(crate) const GROUP_BY_MONTH_BELOW: i32 = 240;

pub(crate) const GROUP_BY_YEAR_BELOW: i32 = 90;

/// How the timeline sections its photos, set by the zoom level (see
/// [`grouping_for`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grouping {
    Day,
    Month,
    Year,
}

/// The grouping that suits a target tile size.
pub(crate) fn grouping_for(row_height: i32) -> Grouping {
    if row_height < GROUP_BY_YEAR_BELOW {
        Grouping::Year
    } else if row_height < GROUP_BY_MONTH_BELOW {
        Grouping::Month
    } else {
        Grouping::Day
    }
}

/// Gap between tiles, horizontally and vertically. Tight on purpose: the grid
/// should read as a sheet of photographs, not as a deck of cards.
pub(crate) const TILE_GAP: i32 = 2;

/// How many thumbnails one on-demand [`Request::PhotoThumbs`] batch asks for.
/// Small, so the first tiles on screen fill in quickly rather than the whole
/// page landing at once.
pub(crate) const THUMB_BATCH: usize = 16;

/// Idle pause before a thumbnail batch is sent, so a fast scroll coalesces into
/// one request per settle instead of one per row that flickers past.
pub(crate) const THUMB_DEBOUNCE: Duration = Duration::from_millis(60);

/// How long to wait before asking again for a thumbnail the daemon is generating
/// itself. That means downloading the photo's full file, so the wait is measured
/// in seconds, not milliseconds.
pub(crate) const THUMB_RETRY: Duration = Duration::from_secs(4);

/// Decoded thumbnail pixels held in memory, evicted least-recently-*used*
/// first. Budgeted by bytes rather than by count, because one oversized
/// thumbnail costs as much as dozens of ordinary ones. A 512 px thumbnail is
/// about 600 KiB decoded, so this holds roughly 900 of them: at the justified
/// row density 600 was under two screens' worth, and a scroll down and back up
/// then had to re-fetch and re-decode everything it had just shown.
pub(crate) const TEXTURE_CACHE_BYTES: usize = 512 * 1024 * 1024;

/// What a decoded texture costs [`TEXTURE_CACHE_BYTES`]: four bytes a pixel.
pub(crate) fn texture_bytes(width: i32, height: i32) -> usize {
    let width = usize::try_from(width).unwrap_or(0);
    let height = usize::try_from(height).unwrap_or(0);
    width.saturating_mul(height).saturating_mul(4).max(1)
}

/// How many thumbnails [`schedule_decode`] decodes at once.
const DECODE_BATCH: usize = 4;

/// How many tiles beyond the realised rows [`prefetch_thumbs`] warms, so a tile
/// is decoded before it is scrolled onto rather than after.
pub(crate) const THUMB_PREFETCH: usize = 32;

/// How close to the top or bottom edge a drag-select has to come before the
/// timeline scrolls under it, how far one tick scrolls at the very edge, and
/// how often it ticks.
const DRAG_EDGE: f64 = 48.0;

const DRAG_SCROLL_STEP: f64 = 24.0;

const DRAG_SCROLL_TICK: Duration = Duration::from_millis(16);

/// Pause after a resize/zoom before the visible sections are re-flowed.
pub(crate) const RELAYOUT_DEBOUNCE: Duration = Duration::from_millis(80);

/// One section of the photos timeline: a heading plus the photos captured that
/// day (or month, or year — see [`Grouping`]), in timeline order. Built from the flat [`Ui::gallery_model`] by
/// [`group_photos`], then flattened into [`GalleryRow`]s for rendering.
pub(crate) struct PhotoGroup {
    /// "Today", "Yesterday", or e.g. "3 June 2026".
    pub(crate) heading: String,
    pub(crate) photos: Vec<PhotoItem>,
}

/// One item of the ListView's model — the unit the gallery virtualises at.
///
/// A whole day is *not* one item: a Google Photos Takeout drops thousands of
/// photos onto a single date, and one ListView item per day means GTK builds
/// every one of those tiles in one bind, on the main thread, before the row can
/// be shown. Splitting the day into its grid rows keeps a bind to a handful of
/// widgets no matter how big the day is.
pub(crate) enum GalleryRow {
    /// The "On this day" strip, as the first row of the whole, unfiltered
    /// timeline. A row rather than a strip above the list: hiding a strip
    /// outside the list as the user scrolled resized the viewport under them,
    /// and the list shook between the two heights near the top.
    Memories,
    /// A section heading: "Today", "3 June 2026", with the check that picks
    /// every photo under it.
    Heading(SectionHeading),
    /// One row of a day's grid, already justified to the current width and zoom.
    Tiles {
        /// The heading of the section the row belongs to, for the heading that
        /// floats over the grid.
        section: String,
        tiles: Vec<Tile>,
        /// True for the last row of its day, which carries the section's bottom
        /// margin so days stay visually separated.
        last: bool,
    },
}

pub(crate) struct BoundRow {
    anchor: Option<String>,
    widget: gtk4::Box,
    item: glib::WeakRef<gtk4::ListItem>,
}

/// A section heading row.
#[derive(Clone, PartialEq)]
pub(crate) struct SectionHeading {
    pub(crate) label: String,
    /// The photos of the section, which its check selects.
    pub(crate) uids: Vec<String>,
    /// Whether the grid is in selection mode, and whether every photo of the
    /// section is picked.
    pub(crate) selecting: bool,
    pub(crate) selected: bool,
}

impl GalleryRow {
    /// The section the row belongs to.
    fn section(&self) -> Option<&str> {
        match self {
            GalleryRow::Memories => None,
            GalleryRow::Heading(heading) => Some(&heading.label),
            GalleryRow::Tiles { section, .. } => Some(section),
        }
    }

    /// The uid of the row's first photo, or `None` for a heading — the anchor a
    /// relayout scrolls back to.
    fn anchor(&self) -> Option<String> {
        match self {
            GalleryRow::Memories | GalleryRow::Heading(_) => None,
            GalleryRow::Tiles { tiles, .. } => tiles.first().map(|t| t.photo.uid.clone()),
        }
    }

    /// Whether re-rendering `self` would produce exactly what `other` shows —
    /// the test [`repaint_gallery`] diffs on, so appending a page only touches
    /// the rows that actually changed.
    fn same_as(&self, other: &GalleryRow) -> bool {
        match (self, other) {
            (GalleryRow::Memories, GalleryRow::Memories) => true,
            (GalleryRow::Heading(a), GalleryRow::Heading(b)) => a == b,
            (
                GalleryRow::Tiles {
                    tiles: a,
                    last: al,
                    section: sa,
                },
                GalleryRow::Tiles {
                    tiles: b,
                    last: bl,
                    section: sb,
                },
            ) => {
                al == bl
                    && sa == sb
                    && a.len() == b.len()
                    && a.iter().zip(b).all(|(x, y)| {
                        x.photo.uid == y.photo.uid
                            && x.photo.capture_time == y.photo.capture_time
                            && x.photo.name == y.photo.name
                            && x.photo.thumb_path == y.photo.thumb_path
                            && x.photo.no_thumb == y.photo.no_thumb
                            && x.photo.kind == y.photo.kind
                            && x.photo.group_size == y.photo.group_size
                            && x.photo.has_raw == y.photo.has_raw
                            && x.photo.ratio == y.photo.ratio
                            && x.photo.place_id == y.photo.place_id
                            && x.width == y.width
                            && x.height == y.height
                            && x.selecting == y.selecting
                            && x.selected == y.selected
                            && x.grouping == y.grouping
                            && x.photo.favorite == y.photo.favorite
                    })
            }
            _ => false,
        }
    }

    /// Whether `self` holds the same photos in the same boxes as `other`, so
    /// the row on screen can show `self` without being laid out again. What may
    /// differ is what a tile says about its photo: a check, a star, a badge.
    fn same_layout(&self, other: &GalleryRow) -> bool {
        match (self, other) {
            (GalleryRow::Memories, GalleryRow::Memories) => true,
            (GalleryRow::Heading(a), GalleryRow::Heading(b)) => {
                a.label == b.label && a.uids == b.uids
            }
            (
                GalleryRow::Tiles {
                    tiles: a,
                    last: al,
                    section: sa,
                },
                GalleryRow::Tiles {
                    tiles: b,
                    last: bl,
                    section: sb,
                },
            ) => {
                al == bl
                    && sa == sb
                    && a.len() == b.len()
                    && a.iter().zip(b).all(|(x, y)| {
                        x.photo.uid == y.photo.uid && x.width == y.width && x.height == y.height
                    })
            }
            _ => false,
        }
    }
}

/// The widgets [`build_gallery_page`] hands back to [`build_window`].
pub(crate) struct GalleryWidgets {
    pub(crate) drive_galleries: gtk4::FlowBox,
    pub(crate) drive_status: gtk4::Label,
    pub(crate) add_gallery: gtk4::Button,
    pub(crate) hidden_albums: gtk4::Button,
    /// Flat, newest-first list of every loaded photo. Backs the lightbox's
    /// prev/next navigation; the visible sections are derived from it.
    pub(crate) model: gio::ListStore,
    /// Day sections rendered by the ListView, derived from `model`.
    pub(crate) groups: gio::ListStore,
    /// Swaps between the timeline, the empty/loading/error status page, and the
    /// Albums grid.
    pub(crate) content: gtk4::Stack,
    pub(crate) status: adw::StatusPage,
    pub(crate) title: adw::WindowTitle,
    pub(crate) pager: Spinner,
    pub(crate) scrubber: Scrubber,
    /// Says a Google Photos import is running, with a way to its page.
    pub(crate) import_banner: adw::Banner,
    /// The bar that counts uploads from this computer through, under the
    /// header while any run.
    pub(crate) upload_bar: UploadBar,
    pub(crate) list: gtk4::ListView,
    pub(crate) scroll: gtk4::ScrolledWindow,
    pub(crate) retry: gtk4::Button,
    pub(crate) upload: adw::SplitButton,
    pub(crate) empty_actions: gtk4::Box,
    pub(crate) empty_upload: gtk4::Button,
    pub(crate) empty_import: gtk4::Button,
    /// The Select button and what selection mode shows.
    pub(crate) select_btn: gtk4::Button,
    pub(crate) selection: SelectionBar,
    pub(crate) more: gtk4::MenuButton,
    pub(crate) gallery_actions: gtk4::Box,
    pub(crate) upload_face: adw::ButtonContent,
    pub(crate) float_heading: gtk4::Revealer,
    pub(crate) float_label: gtk4::Label,
    /// The page menu's "Square Tiles" check.
    pub(crate) square_action: gio::SimpleAction,
    /// The Albums grid, its own status page and the stack between them, plus the
    /// Photos/Albums switcher and the back button out of an album.
    pub(crate) albums: gtk4::FlowBox,
    pub(crate) albums_stack: gtk4::Stack,
    pub(crate) albums_status: adw::StatusPage,
    pub(crate) view_switch: ToggleGroup,
    pub(crate) places: Rc<PlacesPage>,
    pub(crate) back: gtk4::Button,
    /// The kind toggles and date jump, as one box so an album view can hide them.
    pub(crate) filters: gtk4::Box,
    /// The All / Photos / Videos / Raw filter toggles, in that order (index maps
    /// to [`kind_for_tab`]).
    pub(crate) tabs: ToggleGroup,
    pub(crate) favorites_row: adw::SwitchRow,
    pub(crate) not_in_album_row: adw::SwitchRow,
    /// The "On this day" strip and the box its cards go into.
    pub(crate) memories: gtk4::Box,
    pub(crate) memory_cards: gtk4::Box,
    /// The month row of the Filters popover, populated with the timeline's months.
    pub(crate) dates: adw::ComboRow,
    pub(crate) filter_btn: gtk4::MenuButton,
    pub(crate) filter_count: gtk4::Label,
    pub(crate) clear_filters: gtk4::Button,
}

/// The Photos page: a [`gtk4::ListView`] of day sections, each a heading over
/// that day's photos laid out as justified rows (see [`justify_rows`]) — every
/// photo at its own aspect ratio, every row filled edge to edge.
///
/// A ListView of sections rather than one flat GridView because GTK's grid has no
/// row headers and forces square cells: the justified rows and the date headings
/// both need per-row structure, and the ListView only realises the sections on
/// screen, which is what keeps a 10,000-photo timeline cheap. The factory is
/// installed by [`wire_gallery`], which has the [`Ui`] the tiles need (zoom
/// level, thumbnail cache, click-to-open).
pub(crate) fn build_gallery_page() -> (gtk4::Widget, GalleryWidgets) {
    let model = gio::ListStore::new::<BoxedAnyObject>();
    let groups = gio::ListStore::new::<BoxedAnyObject>();

    let selection = gtk4::NoSelection::new(Some(groups.clone()));
    let list = gtk4::ListView::builder()
        .model(&selection)
        .single_click_activate(false)
        .build();
    list.add_css_class("gallery-sections");

    // Shown only when a load failed because the mount is down; restarts it.
    let retry = retry_button();

    // The empty-timeline state's two ways forward. `StatusPage` takes one child,
    // so Retry and these share a box and each is shown only for its own state.
    let empty_upload = gtk4::Button::builder()
        .label(gettext("Upload photos"))
        .build();
    empty_upload.add_css_class("pill");
    empty_upload.add_css_class("suggested-action");
    let empty_import = gtk4::Button::builder()
        .label(gettext("Import from Google Photos"))
        .build();
    empty_import.add_css_class("pill");
    let empty_actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    empty_actions.set_halign(gtk4::Align::Center);
    empty_actions.set_visible(false);
    empty_actions.append(&empty_upload);
    empty_actions.append(&empty_import);

    let status_child = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    status_child.append(&retry);
    status_child.append(&empty_actions);

    let status = adw::StatusPage::builder()
        .icon_name("pdfs-photos-symbolic")
        .vexpand(true)
        .child(&status_child)
        .build();
    status.add_css_class("compact");

    // The timeline pages itself in as the scroll nears the bottom (see
    // [`wire_gallery`]); this only says a page is on its way.
    let pager = spinner();
    pager.set_halign(gtk4::Align::Center);
    pager.set_margin_bottom(6);
    pager.set_visible(false);

    // Horizontal scrolling is never wanted: the grid is sized to the viewport
    // width. External rather than Never, which would make the widest row the
    // window's minimum width, so a row laid out a pixel too wide would push the
    // window wider, and the next layout wider still.
    let scroll = gtk4::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::External)
        .child(&list)
        .build();

    // Leaves an open album for the grid it came from. Only an open album shows
    // it — the Albums toggle is what leaves the grid itself.
    let back = gtk4::Button::builder()
        .icon_name("go-previous-symbolic")
        .tooltip_text(gettext("Back to albums"))
        .valign(gtk4::Align::Center)
        .visible(false)
        .build();
    back.add_css_class("flat");
    back.add_css_class("circular");

    // Importing a Google Photos export is another way of adding photos, so it
    // sits in the Upload button's own menu. `label` and `icon_name` both
    // replace a button's child, so the pair needs an `adw::ButtonContent` to
    // show together.
    let upload_menu = gio::Menu::new();
    upload_menu.append(
        Some(&gettext("Import from Google Photos…")),
        Some("win.show-import"),
    );
    let upload_face = adw::ButtonContent::builder()
        .label(pgettext("verb", "Upload"))
        .icon_name("pdfs-upload-symbolic")
        .build();
    let upload = adw::SplitButton::builder()
        .child(&upload_face)
        .menu_model(&upload_menu)
        .tooltip_text(gettext("Upload photos and videos"))
        .dropdown_tooltip(gettext("More ways to add photos"))
        .valign(gtk4::Align::Center)
        .build();
    upload.add_css_class("suggested-action");

    // Hunting for duplicates is a rarer, heavier job than adding one photo, so
    // it waits in the page menu rather than taking a header button.
    let page_menu = gio::Menu::new();
    // Each photo at its own shape is the default; a grid of squares is the
    // other way to see a library, and some prefer its even sheet.
    let view_section = gio::Menu::new();
    view_section.append(Some(&gettext("Square Tiles")), Some("photos.square-tiles"));
    page_menu.append_section(None, &view_section);
    let tools_section = gio::Menu::new();
    tools_section.append(
        Some(&gettext("Find Duplicates…")),
        Some("win.find-duplicates"),
    );
    page_menu.append_section(None, &tools_section);
    let square_action = gio::SimpleAction::new_stateful("square-tiles", None, &false.to_variant());
    let page_actions = gio::SimpleActionGroup::new();
    page_actions.add_action(&square_action);
    let more = gtk4::MenuButton::builder()
        .icon_name("view-more-symbolic")
        .tooltip_text(gettext("More"))
        .valign(gtk4::Align::Center)
        .menu_model(&page_menu)
        .build();
    more.add_css_class("flat");

    // An open Drive gallery's own buttons live in the header too, not in a row
    // of their own above its grid: that row took height from the photos and
    // left its button touching the first row of tiles.
    let gallery_actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    gallery_actions.set_visible(false);

    // Picking photos is a mode: the button enters it, and the header then
    // trades the page's own controls for Cancel and a count, as GNOME apps do.
    let select_btn = gtk4::Button::builder()
        .icon_name("selection-mode-symbolic")
        .tooltip_text(gettext("Select photos"))
        .valign(gtk4::Align::Center)
        .build();
    select_btn.add_css_class("flat");
    let selection = build_selection_bar();

    // All / Photos / Videos / Raw filter. Linked toggles acting as one segmented
    // control: exactly one is active, and flipping it reloads the timeline
    // filtered to that kind (wired in [`wire_gallery`]). Labels gain live counts
    // once a page lands.
    let labels: [String; 4] = std::array::from_fn(tab_label);
    let tabs = ToggleGroup::new(&labels.each_ref().map(|label| (label.as_str(), None)));
    tabs.set_round();

    // Favorites, "not in an album" and the month: the filters that cut across
    // the kind tabs, together in one popover so the row stays short. The tabs
    // stay out in the open because their counts are worth a glance.
    let favorites_row = adw::SwitchRow::builder()
        .title(gettext("Only favorites"))
        .build();
    let not_in_album_row = adw::SwitchRow::builder()
        .title(gettext("Only photos not in an album"))
        .build();
    // "All dates" plus a row per month, filled in once the timeline's months are
    // known (see [`refresh_photo_months`]).
    let dates = adw::ComboRow::builder()
        .title(gettext("Month"))
        .model(&gtk4::StringList::new(&[gettext("All dates").as_str()]))
        .build();
    let filter_list = gtk4::ListBox::new();
    filter_list.set_selection_mode(gtk4::SelectionMode::None);
    filter_list.add_css_class("boxed-list");
    filter_list.append(&favorites_row);
    filter_list.append(&not_in_album_row);
    filter_list.append(&dates);
    let clear_filters = gtk4::Button::builder()
        .label(gettext("Clear filters"))
        .halign(gtk4::Align::End)
        .sensitive(false)
        .build();
    clear_filters.add_css_class("flat");
    let filter_panel = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    filter_panel.set_width_request(340);
    filter_panel.append(&filter_list);
    filter_panel.append(&clear_filters);
    let filter_popover = gtk4::Popover::builder().child(&filter_panel).build();

    // The Filters button, with a badge counting the active filters, kind
    // included, so a filtered timeline is never mistaken for the whole one.
    let filter_count = gtk4::Label::builder().visible(false).build();
    filter_count.add_css_class("filter-count");
    let filter_face = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    filter_face.append(&gtk4::Image::from_icon_name("pdfs-filter-symbolic"));
    filter_face.append(&gtk4::Label::new(Some(&gettext("Filters"))));
    filter_face.append(&filter_count);
    let filter_btn = gtk4::MenuButton::builder()
        .child(&filter_face)
        .popover(&filter_popover)
        .build();
    filter_btn.add_css_class("pill");

    // The kind toggles and the Filters button travel together: they filter the
    // timeline, and neither applies to the album grid or to an open album.
    // One row: the kind tabs scroll sideways in a narrow window, and the
    // Filters button stays at the end where it can always be reached.
    let filters = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    filters.set_hexpand(true);
    let tabs_scroll = scroll_sideways(&tabs.widget());
    filters.set_halign(gtk4::Align::Start);
    tabs_scroll.set_propagate_natural_width(true);
    tabs_scroll.set_max_content_width(520);
    filters.append(&tabs_scroll);
    filters.append(&filter_btn);

    // The page's views, as the header's title: navigation belongs in the
    // header, and the grid gets the rows it used to take. "Timeline", not
    // "Photos": the kind filter has a Photos tab too.
    let view_switch = ToggleGroup::new(&[
        (&gettext("Timeline"), None),
        (&gettext("Albums"), None),
        (&gettext("Places"), None),
    ]);
    view_switch.set_icons(&[
        "pdfs-photos-symbolic",
        "pdfs-album-symbolic",
        "mark-location-symbolic",
    ]);
    view_switch.set_round();
    let view_switch_widget = view_switch.widget();
    view_switch_widget.add_css_class("view-switch");
    view_switch_widget.set_valign(gtk4::Align::Center);

    // "On this day": a card per earlier year that has photos from today's
    // date. Shown as the first row of the unfiltered timeline (see
    // [`sync_memories`]), so it scrolls away with the grid.
    let memories_title = gtk4::Label::builder()
        .label(gettext("On this day"))
        .xalign(0.0)
        .build();
    memories_title.add_css_class("heading");
    let memory_cards = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let memory_scroll = gtk4::ScrolledWindow::builder()
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .hscrollbar_policy(gtk4::PolicyType::Automatic)
        .propagate_natural_height(true)
        .child(&memory_cards)
        .build();
    let memories = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    memories.set_hexpand(true);
    memories.set_margin_bottom(4);
    memories.append(&memories_title);
    memories.append(&memory_scroll);

    // The timeline (plus its pager) or the status page, never both.
    let timeline = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    // The scrubber lies over the grid's right edge and only shows when wanted,
    // so the grid keeps its full width.
    let timeline_view = gtk4::Overlay::new();
    timeline_view.set_child(Some(&scroll));
    let scrubber = Scrubber::new(&timeline_view);
    // The section at the top of the grid, once its heading has scrolled off:
    // a long day or month otherwise leaves the user guessing where they are.
    let float_label = gtk4::Label::new(None);
    float_label.add_css_class("gallery-float-heading");
    let float_heading = gtk4::Revealer::builder()
        .transition_type(gtk4::RevealerTransitionType::Crossfade)
        .halign(gtk4::Align::Start)
        .valign(gtk4::Align::Start)
        .margin_top(8)
        .margin_start(8)
        .can_target(false)
        .child(&float_label)
        .build();
    timeline_view.add_overlay(&float_heading);
    timeline.append(&timeline_view);
    timeline.append(&pager);

    // The album grid: cover-first cards that flow to the width they are given.
    let albums = gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .homogeneous(true)
        .row_spacing(18)
        .column_spacing(12)
        .min_children_per_line(2)
        .max_children_per_line(8)
        .valign(gtk4::Align::Start)
        .build();
    albums.add_css_class("photo-album-grid");
    let albums_status = adw::StatusPage::builder()
        .icon_name("pdfs-album-symbolic")
        .vexpand(true)
        .build();
    albums_status.add_css_class("compact");
    let albums_stack = gtk4::Stack::new();
    albums_stack.set_vexpand(true);
    albums_stack.add_named(&albums, Some("grid"));
    albums_stack.add_named(&albums_status, Some("status"));
    let new_album = gtk4::Button::builder()
        .child(
            &adw::ButtonContent::builder()
                .label(gettext("New Album…"))
                .icon_name("list-add-symbolic")
                .build(),
        )
        .action_name("win.new-album")
        .build();
    let drive_galleries = gtk4::FlowBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .homogeneous(true)
        .row_spacing(18)
        .column_spacing(12)
        .min_children_per_line(1)
        .max_children_per_line(8)
        .valign(gtk4::Align::Start)
        .build();
    drive_galleries.add_css_class("photo-album-grid");
    let drive_status = gtk4::Label::builder().xalign(0.0).wrap(true).build();
    drive_status.add_css_class("dim-label");
    let add_gallery = gtk4::Button::builder()
        .child(
            &adw::ButtonContent::builder()
                .label(gettext("Add gallery"))
                .icon_name("list-add-symbolic")
                .build(),
        )
        .build();
    let hidden_albums = gtk4::Button::builder()
        .icon_name("changes-prevent-symbolic")
        .tooltip_text(gettext("Hidden albums"))
        .build();
    let proton_section = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    proton_section.append(&album_section_header(
        &gettext("Proton albums"),
        &[&hidden_albums, &new_album],
    ));
    proton_section.append(&albums_stack);
    let drive_section = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    drive_section.append(&album_section_header(
        &gettext("Drive galleries"),
        &[&add_gallery],
    ));
    drive_section.append(&drive_status);
    drive_section.append(&drive_galleries);
    let album_sections = gtk4::Box::new(gtk4::Orientation::Vertical, 24);
    album_sections.append(&proton_section);
    album_sections.append(&drive_section);
    albums_stack.set_vexpand(false);
    let albums_page = gtk4::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&album_sections)
        .build();

    let places = PlacesPage::new();

    let content = gtk4::Stack::new();
    content.set_vexpand(true);
    content.set_transition_type(gtk4::StackTransitionType::Crossfade);
    content.add_named(&timeline, Some("timeline"));
    content.add_named(&status, Some("status"));
    content.add_named(&albums_page, Some("albums"));
    content.add_named(places.widget(), Some("places"));

    let import_banner = adw::Banner::builder()
        .title(gettext("Importing from Google Photos…"))
        .button_label(pgettext("verb", "View"))
        .action_name("win.show-import")
        .build();

    let upload_bar = UploadBar::new();

    let inner = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    set_page_margins(&inner);
    inner.append(&filters);
    inner.append(&content);

    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    body.append(&import_banner);
    body.append(&upload_bar.revealer);
    body.append(&inner);
    // The title slot holds the view switch on the page itself, the album's or
    // place's name inside one, and the count in selection mode (see
    // [`sync_header`]).
    let title = adw::WindowTitle::new(&gettext("Photos"), "");
    title.set_visible(false);
    let title_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    title_box.append(&view_switch_widget);
    title_box.append(&title);
    title_box.append(&selection.title);
    let (frame, header) = page_frame_with(&title_box, &body);
    frame.add_bottom_bar(&selection.bar);
    frame.insert_action_group("photos", Some(&page_actions));
    header.pack_start(&back);
    header.pack_start(&upload);
    header.pack_end(&more);
    header.pack_end(&gallery_actions);
    header.pack_end(&select_btn);
    header.pack_end(&selection.cancel);

    (
        frame.upcast(),
        GalleryWidgets {
            drive_galleries,
            drive_status,
            add_gallery,
            hidden_albums,
            model,
            groups,
            content,
            status,
            title,
            pager,
            scrubber,
            import_banner,
            upload_bar,
            list,
            scroll,
            retry,
            upload,
            empty_actions,
            empty_upload,
            empty_import,
            select_btn,
            selection,
            more,
            gallery_actions,
            upload_face,
            float_heading,
            float_label,
            square_action,
            tabs,
            favorites_row,
            not_in_album_row,
            memories,
            memory_cards,
            dates,
            filter_btn,
            filter_count,
            clear_filters,
            albums,
            albums_stack,
            albums_status,
            view_switch,
            places,
            back,
            filters,
        },
    )
}

fn album_section_header(title: &str, actions: &[&gtk4::Button]) -> gtk4::Box {
    let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let heading = gtk4::Label::builder()
        .label(title)
        .xalign(0.0)
        .hexpand(true)
        .build();
    heading.add_css_class("title-4");
    header.append(&heading);
    for action in actions {
        action.add_css_class("flat");
        header.append(*action);
    }
    header
}

/// Selection mode's controls, hidden until it starts: the count and Cancel
/// for the header, and the actions along the bottom of the page.
fn build_selection_bar() -> SelectionBar {
    let title = adw::WindowTitle::new(&gettext("Select photos"), "");
    title.set_visible(false);
    let cancel = gtk4::Button::builder()
        .label(gettext("Cancel"))
        .tooltip_text(gettext("Leave selection (Esc)"))
        .valign(gtk4::Align::Center)
        .visible(false)
        .build();
    let action = |icon: &str, tooltip: &str| {
        let button = gtk4::Button::builder()
            .icon_name(icon)
            .tooltip_text(tooltip)
            .valign(gtk4::Align::Center)
            .sensitive(false)
            .build();
        button.add_css_class("flat");
        button
    };
    let favorite = action("starred-symbolic", &gettext("Add to Favorites"));
    let album = action("pdfs-album-symbolic", &gettext("Add to Album…"));
    let remove = action("list-remove-symbolic", &gettext("Remove from Album"));
    remove.set_visible(false);
    let save = action("folder-download-symbolic", &gettext("Save Copies…"));
    let trash = action("user-trash-symbolic", &gettext("Move to Trash…"));
    trash.remove_css_class("flat");
    trash.add_css_class("destructive-action");
    let bar = gtk4::ActionBar::new();
    bar.set_revealed(false);
    bar.pack_start(&favorite);
    bar.pack_start(&album);
    bar.pack_start(&remove);
    bar.pack_start(&save);
    bar.pack_end(&trash);
    SelectionBar {
        bar,
        title,
        cancel,
        favorite,
        album,
        remove,
        save,
        trash,
    }
}

/// Show what the page's state calls for in its header: the view switch on
/// the page itself, the name and Back inside an album or a place, and the
/// count and Cancel in selection mode. The one place that decides it, so
/// entering an album while selecting cannot leave the two half applied.
pub(crate) fn sync_header(ui: &Rc<Ui>) {
    let gallery = &ui.gallery;
    let selecting = gallery.selecting.get();
    let galleries = gallery.content.visible_child_name().as_deref() == Some("drive-galleries");
    let collection = gallery.in_collection() || galleries;
    let timeline = !galleries && (collection || gallery.view_switch.active() == VIEW_TIMELINE);
    gallery
        .view_switch
        .widget()
        .set_visible(!selecting && !collection);
    gallery.title.set_visible(!selecting && collection);
    gallery.back.set_visible(!selecting && collection);
    gallery.upload.set_visible(!selecting && !collection);
    gallery.more.set_visible(!selecting && !galleries);
    gallery.gallery_actions.set_visible(!selecting && galleries);
    gallery.select_btn.set_visible(!selecting && timeline);
    gallery.selection.title.set_visible(selecting);
    gallery.selection.cancel.set_visible(selecting);
    gallery.selection.bar.set_revealed(selecting);
    let owned_album = gallery
        .album
        .borrow()
        .as_ref()
        .is_some_and(|album| !album.shared);
    gallery.selection.remove.set_visible(owned_album);
}

/// Follow the window's narrow breakpoint: the view switch shows its icons
/// alone, and Upload its icon, so the header keeps room for the window
/// buttons.
pub(crate) fn set_photos_narrow(ui: &Ui, narrow: bool) {
    ui.gallery.view_switch.set_compact(narrow);
    ui.gallery.upload_face.set_label(&if narrow {
        String::new()
    } else {
        pgettext("verb", "Upload")
    });
    if let Some(counts) = ui.gallery.counts.get() {
        update_gallery_tabs(ui, counts);
    }
}

/// The [`PhotoKind`] filter a gallery tab index selects: index 0 is All (no
/// filter), then Photos / Videos / Raw. Index-aligned with the toggle array.
pub(crate) fn kind_for_tab(index: usize) -> Option<PhotoKind> {
    match index {
        1 => Some(PhotoKind::Photo),
        2 => Some(PhotoKind::Video),
        3 => Some(PhotoKind::Raw),
        _ => None,
    }
}

/// The `[from, to)` epoch-second window of a local calendar month, or `None` if
/// the date is somehow unrepresentable. Computed with glib so month rollover and
/// the local timezone (matching the daemon's month buckets) are handled for us.
pub(crate) fn month_range(year: i32, month: i32) -> Option<(i64, i64)> {
    let start = glib::DateTime::from_local(year, month, 1, 0, 0, 0.0).ok()?;
    let end = start.add_months(1).ok()?;
    Some((start.to_unix(), end.to_unix()))
}

/// "June 2024": a calendar month in the user's language, for the date jump
/// and the scrubber. The month name comes from glib, so it follows the locale.
pub(crate) fn month_label(year: i32, month: i32) -> String {
    // Translators: strftime format for a month on its own, such as "June 2024". %OB is the month name in its standalone (nominative) form; use %B if your language has no separate form.
    let format = gettext("%OB %Y");
    glib::DateTime::from_local(year, month, 1, 0, 0, 0.0)
        .and_then(|date| date.format(&format))
        .map(|label| label.to_string())
        .unwrap_or_else(|_| format!("{year}-{month:02}"))
}

/// How many timeline filters are on: the kind, favorites, "not in an album"
/// and the month each count once.
pub(crate) fn active_filters(
    kind: Option<PhotoKind>,
    favorites: bool,
    not_in_album: bool,
    range: Option<(i64, i64)>,
) -> usize {
    [kind.is_some(), favorites, not_in_album, range.is_some()]
        .into_iter()
        .filter(|on| *on)
        .count()
}

/// Show the active filter count on the Filters button, and offer "Clear
/// filters" only when there is something to clear.
fn sync_filter_badge(ui: &Rc<Ui>) {
    let n = active_filters(
        ui.gallery.kind.get(),
        ui.gallery.favorites.get(),
        ui.gallery.not_in_album.get(),
        ui.gallery.range.get(),
    );
    ui.gallery.filter_count.set_label(&n.to_string());
    ui.gallery.filter_count.set_visible(n > 0);
    ui.gallery.clear_filters.set_sensitive(n > 0);
}

/// Rebuild the date-jump dropdown for the active kind: ask the daemon which
/// months the timeline spans and turn them into "Month YYYY (count)" rows, each
/// remembering the window it jumps to. Resets the selection to "All dates" — the
/// caller pairs this with a fresh timeline load. Off the UI thread; a failure
/// just leaves the dropdown as it was.
pub(crate) fn refresh_photo_months(ui: &Rc<Ui>) {
    if ui.gallery.months_loading.replace(true) {
        ui.gallery.months_pending.set(true);
        return;
    }
    let kind = ui.gallery.kind.get();
    let rx = spawn_request(ui.dirs.control_socket(), Request::PhotoMonths { kind });
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let reply = rx.recv().await;
        ui.gallery.months_loading.set(false);
        let kind_changed = ui.gallery.kind.get() != kind;
        if ui.gallery.months_pending.replace(false) || kind_changed {
            refresh_photo_months(&ui);
        }
        if kind_changed {
            return;
        }
        let Ok(Ok(Response::PhotoMonths { months })) = reply else {
            return;
        };
        let mut labels = vec![gettext("All dates")];
        let mut ranges: Vec<Option<(i64, i64)>> = vec![None];
        fill_scrubber(&ui, &months);
        for m in months {
            let count = m.count.to_string();
            let month = month_label(m.year, m.month);
            // Translators: a row of the date jump; {month} is a month such as "June 2024", {count} how many photos it holds.
            let label = gettext_f("{month} ({count})", &[("month", &month), ("count", &count)]);
            labels.push(label);
            ranges.push(month_range(m.year, m.month));
        }
        let label_refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();

        // Repopulating resets the selection to 0, which would otherwise fire the
        // handler and reload; suppress that — the caller is already reloading.
        ui.gallery.date_suppress.set(true);
        ui.gallery
            .dates
            .set_model(Some(&gtk4::StringList::new(&label_refs)));
        ui.gallery.dates.set_selected(0);
        *ui.gallery.date_ranges.borrow_mut() = ranges;
        ui.gallery.date_suppress.set(false);
    });
}

/// Label the filter toggles with the whole-timeline `(photos, videos, raw)`
/// counts, so a glance shows how much sits behind each tab. A tab with nothing
/// behind it is disabled — you can't filter to an empty set — but the currently
/// selected one stays clickable so you can always switch back off it. A narrow
/// window has room for the names only.
pub(crate) fn update_gallery_tabs(ui: &Ui, counts: (usize, usize, usize)) {
    ui.gallery.counts.set(Some(counts));
    let (photos, videos, raw) = counts;
    let totals = [photos + videos + raw, photos, videos, raw];
    let active = ui.gallery.tabs.active() as usize;
    for (index, n) in totals.into_iter().enumerate() {
        let tabs = &ui.gallery.tabs;
        let label = if ui.narrow.get() {
            tab_label(index)
        } else {
            format!("{}  {}", tab_label(index), thousands(n))
        };
        tabs.set_label(index as u32, &label);
        tabs.set_enabled(index as u32, n > 0 || index == active);
    }
}

/// The Photos page's views, as indexes into its view switcher.
pub(crate) const VIEW_TIMELINE: u32 = 0;
pub(crate) const VIEW_ALBUMS: u32 = 1;
pub(crate) const VIEW_PLACES: u32 = 2;

/// The name of filter tab `index`: All, Photos, Videos or Raw.
fn tab_label(index: usize) -> String {
    match index {
        // Translators: a Photos filter tab that shows photos, videos and raw files together.
        0 => pgettext("photo filter", "All"),
        1 => pgettext("photo filter", "Photos"),
        2 => pgettext("photo filter", "Videos"),
        // Translators: a Photos filter tab for raw camera files.
        _ => pgettext("photo filter", "Raw"),
    }
}

/// `1422` as `1,422`. Six-figure libraries are ordinary, and an unseparated run
/// of digits in a tab label is unreadable at a glance.
pub(crate) fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Wire the gallery: install the section factory, the zoom gestures, the pager
/// and the upload button. Activating a thumbnail downloads the photo and opens it
/// in the in-app lightbox.
/// Wire the empty-timeline buttons. Upload re-fires the header's own Upload
/// rather than duplicating its file-chooser, so the two can't drift apart.
pub(crate) fn wire_gallery_empty(ui: &Rc<Ui>, upload: &gtk4::Button, import: &gtk4::Button) {
    let ui_upload = ui.clone();
    upload.connect_clicked(move |_| ui_upload.gallery.upload.emit_clicked());
    let ui_import = ui.clone();
    import.connect_clicked(move |_| ui_import.stack.set_visible_child_name("takeout"));
}

/// GTK binds a large window of list rows to estimate the scroll range. Give
/// those rows their height up front and build tile widgets near the viewport.
fn schedule_visible_tiles(ui: &Rc<Ui>) {
    // Keep checking through allocations triggered by zoom and anchor restore.
    if ui.gallery.visible_tiles_pending.replace(3) > 0 {
        return;
    }
    let weak = Rc::downgrade(ui);
    ui.gallery.list.add_tick_callback(move |list, _| {
        let Some(ui) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let height = list.height() as f32;
        let rows: Vec<_> = ui
            .gallery
            .bound
            .borrow()
            .values()
            .filter_map(|row| {
                if row.anchor.is_none()
                    || row.widget.first_child().is_some()
                    || !row.widget.is_mapped()
                {
                    return None;
                }
                let bounds = row.widget.compute_bounds(list)?;
                let near = bounds.height() > 0.0
                    && bounds.y() < height + 180.0
                    && bounds.y() + bounds.height() > -180.0;
                near.then(|| (row.widget.clone(), row.item.upgrade()))
                    .and_then(|(widget, item)| {
                        let row = item?.item()?.downcast::<BoxedAnyObject>().ok()?;
                        Some((widget, row))
                    })
            })
            .collect();
        if !rows.is_empty() {
            let mut pools = ui.gallery.tile_pools.borrow_mut();
            for (widget, row) in rows {
                let row = row.borrow::<GalleryRow>();
                let GalleryRow::Tiles { tiles, .. } = &*row else {
                    continue;
                };
                let pool = pools.entry(widget.clone()).or_default();
                while pool.len() < tiles.len() {
                    pool.push(TileWidget::new(&ui));
                }
                for (tile_widget, tile) in pool.iter().zip(tiles) {
                    tile_widget.bind(&ui, tile);
                    widget.append(&tile_widget.button);
                }
            }
            schedule_thumbs(&ui);
        }
        let pending = &ui.gallery.visible_tiles_pending;
        let remaining = pending.get().saturating_sub(1);
        pending.set(remaining);
        if remaining == 0 {
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
}

pub(crate) fn wire_gallery(
    ui: &Rc<Ui>,
    list: &gtk4::ListView,
    scroll: &gtk4::ScrolledWindow,
    square_action: &gio::SimpleAction,
) {
    let factory = gtk4::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let item = item.downcast_ref::<gtk4::ListItem>().unwrap();
        // One container for both row kinds: the bind fills it with either a
        // heading label or a strip of tiles from the row's pool (see
        // [`TileWidget`]).
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, TILE_GAP);
        row.set_halign(gtk4::Align::Start);
        item.set_child(Some(&row));
        item.set_activatable(false);
    });

    let ui_bind = ui.clone();
    factory.connect_bind(move |_, item| {
        let item = item.downcast_ref::<gtk4::ListItem>().unwrap();
        let row_box = item.child().and_downcast::<gtk4::Box>().unwrap();
        let obj = item.item().and_downcast::<BoxedAnyObject>().unwrap();
        let row = obj.borrow::<GalleryRow>();

        while let Some(child) = row_box.first_child() {
            row_box.remove(&child);
        }
        row_box.set_halign(gtk4::Align::Start);
        row_box.set_height_request(match &*row {
            GalleryRow::Tiles { tiles, .. } => tiles.first().map_or(1, |tile| tile.height),
            _ => -1,
        });
        match &*row {
            GalleryRow::Memories => {
                // One strip widget, moved into whichever row box shows it.
                let strip = &ui_bind.gallery.memories;
                if let Some(parent) = strip.parent().and_downcast::<gtk4::Box>() {
                    parent.remove(strip);
                }
                row_box.set_halign(gtk4::Align::Fill);
                row_box.set_margin_top(8);
                row_box.set_margin_bottom(0);
                row_box.append(strip);
            }
            GalleryRow::Heading(heading) => {
                row_box.set_margin_top(8);
                row_box.set_margin_bottom(0);
                row_box.append(&section_heading_widget(&ui_bind, heading));
            }
            GalleryRow::Tiles { last, .. } => {
                row_box.set_margin_top(0);
                // The last row of a day carries the gap to the next heading.
                row_box.set_margin_bottom(if *last { 4 } else { TILE_GAP });
                schedule_visible_tiles(&ui_bind);
            }
        }
        ui_bind.gallery.bound.borrow_mut().insert(
            item.position(),
            BoundRow {
                anchor: row.anchor(),
                widget: row_box,
                item: item.downgrade(),
            },
        );
    });

    // ListView recycles row widgets, so a scrolled-away row must give up its
    // claim on them — otherwise a thumbnail landing late would paint into a tile
    // that now shows a different photo. Only claims this row widget still
    // holds are given up: after a re-flow, the same photo (and the same
    // position) is often bound again in another row before this one unbinds.
    let ui_unbind = ui.clone();
    factory.connect_unbind(move |_, item| {
        let item = item.downcast_ref::<gtk4::ListItem>().unwrap();
        let Some(row_box) = item.child() else {
            return;
        };
        ui_unbind
            .gallery
            .bound
            .borrow_mut()
            .retain(|_, row| row.widget.upcast_ref::<gtk4::Widget>() != &row_box);
        let pools = ui_unbind.gallery.tile_pools.borrow();
        if let Some(pool) = row_box
            .downcast_ref::<gtk4::Box>()
            .and_then(|row| pools.get(row))
        {
            for widget in pool {
                widget.release(&ui_unbind);
            }
        }
    });
    let ui_teardown = ui.clone();
    factory.connect_teardown(move |_, item| {
        let item = item.downcast_ref::<gtk4::ListItem>().unwrap();
        if let Some(row_box) = item.child().and_downcast::<gtk4::Box>() {
            ui_teardown.gallery.tile_pools.borrow_mut().remove(&row_box);
        }
    });
    list.set_factory(Some(&factory));

    // The grid divides the content width, so a resize re-flows whatever is on
    // screen (offscreen sections pick the new width up when they bind). The
    // width is the viewport's, read from the horizontal adjustment's page
    // size: the list's own width follows its widest row, so laying rows out to
    // it would feed each layout's rounding into the next, wider one.
    let ui_width = ui.clone();
    scroll
        .hadjustment()
        .connect_page_size_notify(move |adjustment| {
            let width = adjustment.page_size() as i32;
            if width > 0 && width != ui_width.gallery.width.get() {
                ui_width.gallery.width.set(width);
                schedule_relayout(&ui_width);
            }
        });

    // Page the timeline in while the user is still a screen and a half from the
    // end, so scrolling at a normal pace never reaches it.
    let ui_scroll = ui.clone();
    scroll.vadjustment().connect_value_changed(move |adj| {
        schedule_visible_tiles(&ui_scroll);
        let last = ui_scroll.gallery.scroll_offset.replace(adj.value());
        if (adj.value() - last).abs() > 1.0 {
            ui_scroll.gallery.scrolling_down.set(adj.value() > last);
        }
        let near_end = adj.value() + adj.page_size() >= adj.upper() - adj.page_size() * 1.5;
        if near_end && ui_scroll.gallery.has_more.get() {
            load_gallery(&ui_scroll, true);
        }
        sync_scrubber_position(&ui_scroll);
        sync_float_heading(&ui_scroll);
        ui_scroll.gallery.scrubber.flash();
    });
    // Zooming out or making the window taller can leave every loaded photo on
    // one screen. Nothing scrolls then, so the scrolling above never asks for
    // the next page: ask whenever the content shrinks under the viewport.
    let ui_fill = ui.clone();
    scroll.vadjustment().connect_changed(move |_| {
        schedule_visible_tiles(&ui_fill);
        fill_viewport(&ui_fill);
    });
    wire_scrubber(ui);
    wire_drag_select(ui);

    // Ctrl+scroll zoom. Capture phase so the ScrolledWindow doesn't eat the event
    // and scroll the page out from under the gesture.
    let zoom_scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
    zoom_scroll.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let ui_zoom = ui.clone();
    zoom_scroll.connect_scroll(move |controller, _dx, dy| {
        if !controller
            .current_event_state()
            .contains(gtk4::gdk::ModifierType::CONTROL_MASK)
            || dy == 0.0
        {
            return glib::Propagation::Proceed;
        }
        // Scroll up (negative dy) zooms in, i.e. bigger tiles.
        zoom_gallery(&ui_zoom, if dy < 0.0 { ROW_STEP } else { -ROW_STEP });
        glib::Propagation::Stop
    });
    scroll.add_controller(zoom_scroll);

    // Ctrl+plus / Ctrl+minus / Ctrl+0, the keyboard equivalents, and the two
    // keys selection mode owns.
    let zoom_keys = gtk4::EventControllerKey::new();
    let ui_keys = ui.clone();
    zoom_keys.connect_key_pressed(move |_, key, _code, state| {
        if ui_keys.gallery.selecting.get() {
            match key.name().as_deref() {
                Some("Escape") => {
                    set_selection_mode(&ui_keys, false);
                    return glib::Propagation::Stop;
                }
                Some("Delete" | "KP_Delete") => {
                    delete_selected(&ui_keys);
                    return glib::Propagation::Stop;
                }
                _ => {}
            }
        }
        if !state.contains(gtk4::gdk::ModifierType::CONTROL_MASK) {
            return glib::Propagation::Proceed;
        }
        match key.name().as_deref() {
            Some("plus" | "equal" | "KP_Add") => zoom_gallery(&ui_keys, ROW_STEP),
            Some("minus" | "KP_Subtract") => zoom_gallery(&ui_keys, -ROW_STEP),
            Some("0" | "KP_0") => set_gallery_tile(&ui_keys, ROW_DEFAULT),
            Some("a" | "A") => select_all_photos(&ui_keys),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    list.add_controller(zoom_keys);

    let ui_select = ui.clone();
    ui.gallery
        .select_btn
        .connect_clicked(move |_| set_selection_mode(&ui_select, true));
    let ui_view = ui.clone();
    ui.gallery
        .view_switch
        .connect_changed(move |_| sync_header(&ui_view));
    sync_header(ui);
    let selection = ui.gallery.selection.clone();
    let ui_cancel = ui.clone();
    selection
        .cancel
        .connect_clicked(move |_| set_selection_mode(&ui_cancel, false));
    let ui_favorite = ui.clone();
    selection
        .favorite
        .connect_clicked(move |_| favorite_selected(&ui_favorite));
    let ui_album = ui.clone();
    selection.album.connect_clicked(move |_| {
        let uids: Vec<String> = ui_album.gallery.selected.borrow().iter().cloned().collect();
        prompt_add_to_album(&ui_album, uids, None);
    });
    let ui_remove = ui.clone();
    selection.remove.connect_clicked(move |_| {
        let album = ui_remove.gallery.album.borrow().clone();
        if let Some(album) = album {
            let uids: Vec<String> = ui_remove
                .gallery
                .selected
                .borrow()
                .iter()
                .cloned()
                .collect();
            remove_from_album(&ui_remove, &album, uids);
        }
    });
    let ui_save = ui.clone();
    selection
        .save
        .connect_clicked(move |_| save_selected(&ui_save));
    let ui_trash = ui.clone();
    selection
        .trash
        .connect_clicked(move |_| delete_selected(&ui_trash));

    // The grid's shape, as the page menu's check and as saved for next time.
    ui.gallery.row_height.set(
        ui.dirs
            .load_config()
            .photos_view
            .row_height
            .unwrap_or(ROW_DEFAULT)
            .clamp(ROW_MIN, ROW_MAX),
    );
    let square = ui.dirs.load_config().photos_view.square;
    ui.gallery.square.set(square);
    square_action.set_state(&square.to_variant());
    let ui_square = ui.clone();
    square_action.connect_activate(move |action, _| {
        let square = !ui_square.gallery.square.get();
        action.set_state(&square.to_variant());
        ui_square.gallery.square.set(square);
        save_photos_view(&ui_square);
        relayout_gallery(&ui_square);
    });

    // Photos and videos dropped on the timeline upload into it, the empty
    // timeline's status page included.
    let content = ui.gallery.content.clone();
    let drop = gtk4::DropTarget::new(
        gtk4::gdk::FileList::static_type(),
        gtk4::gdk::DragAction::COPY,
    );
    let ui_drop = ui.clone();
    drop.connect_accept(move |_, drop| {
        let gallery = &ui_drop.gallery;
        // Photos dragged out of the timeline are already in it.
        drop.drag().is_none()
            && !gallery.in_collection()
            && gallery.view_switch.active() == VIEW_TIMELINE
            && gallery.library.get()
            && *ui_drop.mounted.borrow()
    });
    let content_enter = content.clone();
    drop.connect_enter(move |_, _, _| {
        content_enter.add_css_class("files-drop-active");
        gtk4::gdk::DragAction::COPY
    });
    let content_leave = content.clone();
    drop.connect_leave(move |_| content_leave.remove_css_class("files-drop-active"));
    let ui_dropped = ui.clone();
    let content_drop = content.clone();
    drop.connect_drop(move |_, value, _, _| {
        content_drop.remove_css_class("files-drop-active");
        let Ok(files) = value.get::<gtk4::gdk::FileList>() else {
            return false;
        };
        let paths: Vec<PathBuf> = files
            .files()
            .iter()
            .filter_map(|file| file.path())
            .collect();
        upload_media(&ui_dropped, paths);
        true
    });
    content.add_controller(drop);

    // Filter toggles: flipping to a tab reloads the timeline filtered to that
    // kind. A redundant toggle to the already-current kind is a no-op.
    let ui_tab = ui.clone();
    ui.gallery.tabs.connect_changed(move |index| {
        let kind = kind_for_tab(index as usize);
        if ui_tab.gallery.kind.get() == kind {
            return;
        }
        ui_tab.gallery.kind.set(kind);
        // A different kind has a different set of months; clearing the active
        // window makes the reload rebuild the date jump for the new kind.
        ui_tab.gallery.range.set(None);
        load_gallery(&ui_tab, false);
    });

    // Each switch restricts the timeline on its own, next to the kind and the
    // month, which both stay as they are.
    let ui_favorites = ui.clone();
    ui.gallery.favorites_row.connect_active_notify(move |row| {
        if ui_favorites.gallery.favorites.replace(row.is_active()) != row.is_active() {
            load_gallery(&ui_favorites, false);
        }
    });
    let ui_unfiled = ui.clone();
    ui.gallery
        .not_in_album_row
        .connect_active_notify(move |row| {
            if ui_unfiled.gallery.not_in_album.replace(row.is_active()) != row.is_active() {
                load_gallery(&ui_unfiled, false);
            }
        });

    // Back to the whole timeline in one reload: the state goes first, so the
    // handler of each widget finds nothing to change.
    let ui_clear = ui.clone();
    ui.gallery.clear_filters.connect_clicked(move |_| {
        let gallery = &ui_clear.gallery;
        gallery.kind.set(None);
        gallery.favorites.set(false);
        gallery.not_in_album.set(false);
        gallery.range.set(None);
        gallery.tabs.set_active(0);
        gallery.favorites_row.set_active(false);
        gallery.not_in_album_row.set_active(false);
        gallery.date_suppress.set(true);
        gallery.dates.set_selected(0);
        gallery.date_suppress.set(false);
        gallery.filter_btn.popdown();
        load_gallery(&ui_clear, false);
    });

    // Date jump: selecting a month loads that window; "All dates" (row 0) clears
    // it. Skipped while the model is being repopulated (see `gallery_date_suppress`).
    let ui_dates = ui.clone();
    ui.gallery.dates.connect_selected_notify(move |dd| {
        if ui_dates.gallery.date_suppress.get() {
            return;
        }
        let range = ui_dates
            .gallery
            .date_ranges
            .borrow()
            .get(dd.selected() as usize)
            .copied()
            .flatten();
        if ui_dates.gallery.range.get() == range {
            return;
        }
        ui_dates.gallery.range.set(range);
        load_gallery(&ui_dates, false);
    });

    let ui_upload = ui.clone();
    ui.gallery.upload.connect_clicked(move |_| {
        let dialog = gtk4::FileDialog::builder()
            .title(gettext("Upload Photos and Videos"))
            .accept_label(pgettext("verb", "Upload"))
            .build();
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some(&gettext("Photos and videos")));
        filter.add_mime_type("image/*");
        filter.add_mime_type("video/*");
        let filters = gio::ListStore::new::<gtk4::FileFilter>();
        filters.append(&filter);
        dialog.set_filters(Some(&filters));

        let ui = ui_upload.clone();
        let parent_win = ui.stack.root().and_downcast::<gtk4::Window>();
        dialog.open_multiple(parent_win.as_ref(), gio::Cancellable::NONE, move |res| {
            // An error here is the dialog being dismissed.
            let Ok(files) = res else {
                return;
            };
            let paths: Vec<PathBuf> = (0..files.n_items())
                .filter_map(|index| files.item(index).and_downcast::<gio::File>())
                .filter_map(|file| file.path())
                .collect();
            upload_media(&ui, paths);
        });
    });
}

/// A section heading: its label, and a check that picks every photo under it.
/// The check shows on hover, and always in selection mode; picking a section
/// starts selection mode, like Ctrl+click on a tile.
fn section_heading_widget(ui: &Rc<Ui>, heading: &SectionHeading) -> gtk4::Box {
    let label = gtk4::Label::builder()
        .label(&heading.label)
        .halign(gtk4::Align::Start)
        .build();
    label.add_css_class("gallery-day");
    let check = gtk4::Button::builder()
        .icon_name(if heading.selected {
            "checkbox-checked-symbolic"
        } else {
            "checkbox-symbolic"
        })
        .tooltip_text(if heading.selected {
            gettext("Deselect these photos")
        } else {
            gettext("Select these photos")
        })
        .valign(gtk4::Align::Center)
        .build();
    check.add_css_class("flat");
    check.add_css_class("circular");
    check.add_css_class("gallery-day-check");
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    row.add_css_class("gallery-heading");
    if heading.selecting {
        row.add_css_class("selecting");
    }
    row.append(&label);
    row.append(&check);
    let ui = ui.clone();
    let uids = heading.uids.clone();
    let selected = heading.selected;
    check.connect_clicked(move |_| select_section(&ui, &uids, !selected));
    row
}

/// Pick or unpick every photo of a section.
fn select_section(ui: &Rc<Ui>, uids: &[String], pick: bool) {
    set_selection_mode(ui, true);
    {
        let mut selected = ui.gallery.selected.borrow_mut();
        for uid in uids {
            if pick {
                selected.insert(uid.clone());
            } else {
                selected.remove(uid);
            }
        }
    }
    *ui.gallery.select_anchor.borrow_mut() = uids.last().cloned();
    sync_selection_bar(ui);
    repaint_gallery(ui);
}

/// Float the heading of the section at the top of the timeline over the grid,
/// while the section's own heading row is scrolled away.
fn sync_float_heading(ui: &Rc<Ui>) {
    let list = &ui.gallery.list;
    let scrolled = list.vadjustment().is_some_and(|adj| adj.value() > 1.0);
    let top = scrolled
        .then(|| {
            let bound = ui.gallery.bound.borrow();
            bound.iter().find_map(|(position, row)| {
                let row = &row.widget;
                let rect = row.compute_bounds(list)?;
                (row.is_mapped() && rect.y() + rect.height() > 0.0).then_some(*position)
            })
        })
        .flatten()
        .and_then(|position| ui.gallery.groups.item(position))
        .and_downcast::<BoxedAnyObject>();
    let section = top.as_ref().and_then(|boxed| {
        let row = boxed.borrow::<GalleryRow>();
        // A heading row at the top already says it.
        match &*row {
            GalleryRow::Tiles { .. } => row.section().map(str::to_string),
            GalleryRow::Memories | GalleryRow::Heading(_) => None,
        }
    });
    if let Some(section) = &section {
        ui.gallery.float_label.set_label(section);
    }
    ui.gallery.float_heading.set_reveal_child(section.is_some());
}

/// The photos in the loaded model with these uids.
fn photos_by_uid(ui: &Rc<Ui>, uids: &HashSet<String>) -> Vec<PhotoItem> {
    let model = &ui.gallery.model;
    (0..model.n_items())
        .filter_map(|index| model.item(index).and_downcast::<BoxedAnyObject>())
        .map(|boxed| boxed.borrow::<PhotoItem>().clone())
        .filter(|photo| uids.contains(&photo.uid))
        .collect()
}

/// Star every selected photo, or unstar them all when every one already is.
fn favorite_selected(ui: &Rc<Ui>) {
    let photos = photos_by_uid(ui, &ui.gallery.selected.borrow());
    let favorite = !photos.iter().all(|photo| photo.favorite);
    let uids: Vec<String> = photos
        .into_iter()
        .filter(|photo| photo.favorite != favorite)
        .map(|photo| photo.uid)
        .collect();
    if uids.is_empty() {
        return;
    }
    let total = uids.len();
    ui.busy_begin();
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let mut changed = 0;
        let mut failure = None;
        for uid in uids {
            let rx = spawn_request(
                ui.dirs.control_socket(),
                Request::SetPhotoFavorite {
                    uid: uid.clone(),
                    favorite,
                },
            );
            match rx.recv().await {
                Ok(Ok(Response::Ok { .. })) => {
                    set_gallery_favorite(&ui, &uid, favorite);
                    changed += 1;
                }
                Ok(Ok(Response::Error { message, .. })) => failure = Some(message),
                _ => failure = Some(gettext("The Proton Drive service didn't respond.")),
            }
        }
        ui.busy_end();
        repaint_gallery(&ui);
        sync_selection_bar(&ui);
        if let Some(message) = failure {
            toast_error(
                &ui,
                &ngettext_f(
                    "Couldn't change {failed} of {n} favorite",
                    "Couldn't change {failed} of {n} favorites",
                    total as u64,
                    &[("failed", &(total - changed).to_string())],
                ),
                &message,
            );
        } else {
            let n = changed as u64;
            toast(
                &ui,
                &if favorite {
                    ngettext_f(
                        "Added {n} photo to Favorites",
                        "Added {n} photos to Favorites",
                        n,
                        &[],
                    )
                } else {
                    ngettext_f(
                        "Removed {n} photo from Favorites",
                        "Removed {n} photos from Favorites",
                        n,
                        &[],
                    )
                },
            );
        }
    });
}

/// Save a copy of every selected photo into a folder the user picks, under
/// its Drive name.
fn save_selected(ui: &Rc<Ui>) {
    let photos = photos_by_uid(ui, &ui.gallery.selected.borrow());
    if photos.is_empty() {
        return;
    }
    let dialog = gtk4::FileDialog::builder()
        .title(gettext("Save Copies"))
        .accept_label(gettext("Save Here"))
        .build();
    let ui = ui.clone();
    let parent = ui_window(&ui);
    dialog.select_folder(parent.as_ref(), gio::Cancellable::NONE, move |res| {
        // An error here is the dialog being dismissed.
        let Some(folder) = res.ok().and_then(|file| file.path()) else {
            return;
        };
        save_copies(&ui, photos, folder);
    });
}

/// Fetch each photo and copy it into `folder`, one at a time so a large
/// selection does not ask the daemon for everything at once.
fn save_copies(ui: &Rc<Ui>, photos: Vec<PhotoItem>, folder: PathBuf) {
    let total = photos.len();
    ui.busy_begin();
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let mut saved = 0;
        let mut failure = None;
        for photo in photos {
            let rx = spawn_request(
                ui.dirs.control_socket(),
                Request::OpenPhoto {
                    uid: photo.uid.clone(),
                },
            );
            let source = match rx.recv().await {
                Ok(Ok(Response::FilePath { path })) => path,
                Ok(Ok(Response::Error { message, .. })) => {
                    failure = Some(message);
                    continue;
                }
                _ => {
                    failure = Some(gettext("The Proton Drive service didn't respond."));
                    continue;
                }
            };
            let name = photo.name.clone().unwrap_or_else(|| photo.uid.clone());
            let folder = folder.clone();
            let copied =
                gio::spawn_blocking(move || copy_without_overwrite(&source, &folder, &name)).await;
            match copied {
                Ok(Ok(())) => saved += 1,
                Ok(Err(e)) => failure = Some(e.to_string()),
                Err(_) => failure = Some(gettext("The copy was interrupted.")),
            }
        }
        ui.busy_end();
        match failure {
            Some(message) => toast_error(
                &ui,
                &ngettext_f(
                    "Couldn't save {failed} of {n} copy",
                    "Couldn't save {failed} of {n} copies",
                    total as u64,
                    &[("failed", &(total - saved).to_string())],
                ),
                &message,
            ),
            None => toast(
                &ui,
                &ngettext_f("Saved {n} copy", "Saved {n} copies", saved as u64, &[]),
            ),
        }
    });
}

/// Copy `source` into `folder` as `name`, or as "name (2)" and so on when that
/// name is taken: a copy never replaces a file that is already there.
pub(crate) fn copy_without_overwrite(
    source: &str,
    folder: &Path,
    name: &str,
) -> std::io::Result<()> {
    let name = Path::new(name).file_name().map_or_else(
        || "photo".into(),
        |name| name.to_string_lossy().into_owned(),
    );
    let (stem, ext) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem.to_string(), format!(".{ext}")),
        _ => (name.clone(), String::new()),
    };
    let mut reader = std::fs::File::open(source)?;
    for n in 1.. {
        let candidate = if n == 1 {
            folder.join(&name)
        } else {
            folder.join(format!("{stem} ({n}){ext}"))
        };
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(out) => return copy_whole(&mut reader, out, &candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!("some numbered name is free")
}

/// Copy `reader` into `out`, the file at `dest`, and take the file away again
/// when that fails: half a photo under the photo's name looks like the photo.
fn copy_whole(
    reader: &mut std::fs::File,
    mut out: std::fs::File,
    dest: &Path,
) -> std::io::Result<()> {
    std::io::copy(reader, &mut out).map(drop).inspect_err(|_| {
        let _ = std::fs::remove_file(dest);
    })
}

/// Copy `source` to `dest`, over the file there. That file is left alone when
/// `source` cannot be opened, or `dest` cannot be written to.
pub(crate) fn copy_over(source: &Path, dest: &Path) -> std::io::Result<()> {
    let mut reader = std::fs::File::open(source)?;
    let out = std::fs::File::create(dest)?;
    copy_whole(&mut reader, out, dest)
}

/// How far the uploads from this computer have come: a count and a bar, so a
/// drop of a few hundred photos shows it is moving. Batches started while one
/// runs join its count.
#[derive(Clone)]
pub(crate) struct UploadBar {
    pub(crate) revealer: gtk4::Revealer,
    label: gtk4::Label,
    progress: gtk4::ProgressBar,
    /// Uploads finished, and uploads asked for, since the bar last emptied.
    count: Rc<Cell<(usize, usize)>>,
}

impl UploadBar {
    fn new() -> Self {
        let label = gtk4::Label::builder()
            .halign(gtk4::Align::Start)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        let progress = gtk4::ProgressBar::builder().hexpand(true).build();
        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        content.set_margin_top(10);
        content.set_margin_bottom(4);
        content.set_margin_start(16);
        content.set_margin_end(16);
        content.append(&label);
        content.append(&progress);
        let revealer = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideDown)
            .child(&content)
            .build();
        Self {
            revealer,
            label,
            progress,
            count: Rc::default(),
        }
    }

    /// Count `n` more uploads in.
    pub(crate) fn add(&self, n: usize) {
        let (done, total) = self.count.get();
        self.count.set((done, total + n));
        self.paint();
    }

    /// Count one upload as finished, whether or not it went through.
    pub(crate) fn finish(&self) {
        let (done, total) = self.count.get();
        let done = (done + 1).min(total);
        if done == total {
            self.count.set((0, 0));
            self.revealer.set_reveal_child(false);
            return;
        }
        self.count.set((done, total));
        self.paint();
    }

    fn paint(&self) {
        let (done, total) = self.count.get();
        if total == 0 {
            return;
        }
        self.label.set_label(&upload_progress_text(done, total));
        self.progress.set_fraction(done as f64 / total as f64);
        self.revealer.set_reveal_child(true);
    }
}

/// "Uploading 3 of 12 items…": the upload under way is number `done + 1`.
pub(crate) fn upload_progress_text(done: usize, total: usize) -> String {
    // Translators: progress above the photo timeline while photos upload; {position} is the upload under way, {n} how many there are.
    ngettext_f(
        "Uploading {position} of {n} item…",
        "Uploading {position} of {n} items…",
        total as u64,
        &[("position", &thousands(done + 1))],
    )
}

/// Upload photos and videos from this computer into the timeline, one after
/// the other, then reload it once.
pub(crate) fn upload_media(ui: &Rc<Ui>, paths: Vec<PathBuf>) {
    let uploads: Vec<(PathBuf, String)> = paths
        .into_iter()
        .filter_map(|path| upload_media_type(&path).map(|media_type| (path, media_type)))
        .collect();
    if uploads.is_empty() {
        toast(ui, &gettext("Only photos and videos can go into Photos"));
        return;
    }
    let total = uploads.len();
    ui.busy_begin();
    if total > 1 {
        ui.gallery.upload_bar.add(total);
    }
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let mut uploaded = 0;
        let mut failure = None;
        for (path, media_type) in uploads {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let rx = spawn_request(
                ui.dirs.control_socket(),
                // The daemon opens the file itself: it runs on this machine,
                // and a photo's bytes through line-delimited JSON is an OOM
                // of both processes (see `Request::UploadPhoto`). It also
                // dates the photo: by its EXIF, or by the file's modification
                // time when it has none.
                Request::UploadPhoto {
                    media_type,
                    name,
                    source_path: path.display().to_string(),
                    capture_time: None,
                },
            );
            match rx.recv().await {
                Ok(Ok(Response::Ok { message })) => {
                    tracing::info!("Photo uploaded: {message}");
                    uploaded += 1;
                }
                Ok(Ok(Response::Error { message, kind })) => failure = Some((message, kind)),
                _ => {
                    failure = Some((
                        gettext("The Proton Drive service didn't respond."),
                        ErrorKind::Remote,
                    ))
                }
            }
            if total > 1 {
                ui.gallery.upload_bar.finish();
            }
        }
        ui.busy_end();
        if uploaded > 0 {
            load_gallery(&ui, false);
        }
        match failure {
            Some((message, kind)) if total == 1 => {
                toast_failure(&ui, &gettext("Couldn't upload photo"), &message, kind)
            }
            Some((message, kind)) => toast_failure(
                &ui,
                &ngettext_f(
                    "Couldn't upload {failed} of {n} item",
                    "Couldn't upload {failed} of {n} items",
                    total as u64,
                    &[("failed", &(total - uploaded).to_string())],
                ),
                &message,
                kind,
            ),
            None if total == 1 => toast(&ui, &gettext("Photo uploaded")),
            None => toast(
                &ui,
                &ngettext_f("Uploaded {n} item", "Uploaded {n} items", total as u64, &[]),
            ),
        }
    });
}

/// The media type Drive records for an upload, or `None` for a file that is
/// neither a photo nor a video. The desktop's MIME database decides, except
/// for a transport stream: it takes `.ts` for TypeScript, so the app's own
/// rule (a `.ts` of a recording's size is a video) goes first.
pub(crate) fn upload_media_type(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let size = std::fs::metadata(path).ok().map(|meta| meta.len());
    let (guess, _) = gio::content_type_guess(Some(name), None);
    let mime = gio::content_type_get_mime_type(&guess)
        .map(|mime| mime.to_string())
        .unwrap_or_default();
    if pdfs_core::control::is_video_file_name(name, size) {
        return Some(if mime.starts_with("video/") {
            mime
        } else {
            "video/mp2t".to_string()
        });
    }
    if mime.starts_with("image/") {
        return Some(mime);
    }
    pdfs_core::control::is_raw_image_name(name).then(|| "application/octet-stream".to_string())
}

/// Save the zoom level and the tile shape for the next run, shortly after the
/// last change.
fn save_photos_view(ui: &Rc<Ui>) {
    if let Some(source) = ui.gallery.zoom_save.borrow_mut().take() {
        source.remove();
    }
    let ui_save = ui.clone();
    let source = glib::timeout_add_local_once(Duration::from_millis(500), move || {
        ui_save.gallery.zoom_save.borrow_mut().take();
        let view = PhotosView {
            row_height: Some(ui_save.gallery.row_height.get()),
            square: ui_save.gallery.square.get(),
        };
        if ui_save.dirs.load_config().photos_view == view {
            return;
        }
        if let Err(e) = ui_save
            .dirs
            .update_config(|config| config.photos_view = view)
        {
            tracing::warn!("cannot save the Photos view: {e}");
        }
    });
    *ui.gallery.zoom_save.borrow_mut() = Some(source);
}

/// One tile of the grid: the photo, and the box [`justify_rows`] sized it to.
#[derive(Clone)]
pub(crate) struct Tile {
    pub(crate) photo: PhotoItem,
    pub(crate) width: i32,
    pub(crate) height: i32,
    /// Whether the grid is in selection mode, and whether this photo is picked.
    /// Carried on the tile rather than read at bind time so the row diff in
    /// [`repaint_gallery`] sees a selection change and rebuilds that row.
    pub(crate) selecting: bool,
    pub(crate) selected: bool,
    /// How the timeline is sectioned, which decides what the caption says.
    pub(crate) grouping: Grouping,
}

/// Break one section's photos into rows spanning `width`.
///
/// Each photo keeps its own shape (see [`plan_justified`]), so a portrait shot
/// is not cropped to a sliver of itself. Two cases stay square: the Year zoom,
/// where the tiles are too small for shape to show and a dense even sheet reads
/// better, and the "Square tiles" choice in the page menu.
pub(crate) fn justify_rows(ui: &Rc<Ui>, photos: &[PhotoItem], width: i32) -> Vec<Vec<Tile>> {
    let selecting = ui.gallery.selecting.get();
    let selected = ui.gallery.selected.borrow();
    let target = ui.gallery.row_height.get();
    let grouping = grouping_for(target);
    let tile = |photo: &PhotoItem, (width, height): (i32, i32)| Tile {
        selecting,
        selected: selecting && selected.contains(&photo.uid),
        grouping,
        photo: photo.clone(),
        width,
        height,
    };
    if ui.gallery.square.get() || grouping == Grouping::Year {
        let (columns, size) = plan_grid(width, target);
        return photos
            .chunks(columns)
            .map(|row| row.iter().map(|photo| tile(photo, (size, size))).collect())
            .collect();
    }
    let ratios: Vec<f64> = photos.iter().map(|photo| tile_ratio(photo.ratio)).collect();
    let mut photos = photos.iter();
    plan_justified(&ratios, width, target)
        .into_iter()
        .map(|row| {
            row.into_iter()
                .zip(photos.by_ref())
                .map(|(size, photo)| tile(photo, size))
                .collect()
        })
        .collect()
}

/// The narrowest and the widest shape a tile may take, as width over height.
/// A panorama at its own shape would be a ribbon, and a screenshot of a phone
/// a thread; past these the thumbnail is cropped to fit.
#[cfg(test)]
const TILE_RATIO_MIN: f64 = 0.5;
#[cfg(test)]
const TILE_RATIO_MAX: f64 = 2.5;

/// The shape a photo's tile takes: its own, clamped, or square while the
/// daemon has not seen a thumbnail of it yet.
pub(crate) fn tile_ratio(ratio: Option<f64>) -> f64 {
    proton_gallery_rs::grid::tile_ratio(ratio.unwrap_or(1.0))
}

/// The justified layout math: tiles of the given shapes, in order, broken into
/// rows that each span `width` exactly, gaps included, at a height near
/// `target`. Returns each row's `(width, height)` sizes.
///
/// A row takes photos until it is at least as wide as `width` at the target
/// height, then keeps or gives back its last photo, whichever leaves the row
/// height nearer the target. The last row of the section is not stretched:
/// two photos from one day stay two photos at the target height, not two
/// photos as tall as the window.
pub(crate) fn plan_justified(ratios: &[f64], width: i32, target: i32) -> Vec<Vec<(i32, i32)>> {
    let Ok(grid) = proton_gallery_rs::grid::plan_sections(
        ratios,
        &[],
        width.clamp(1, 32_768) as u32,
        target.clamp(ROW_MIN, ROW_MAX) as u32,
        TILE_GAP as u32,
    ) else {
        return Vec::new();
    };
    let ends = grid
        .row_starts
        .iter()
        .copied()
        .skip(1)
        .chain(std::iter::once(grid.widths.len() as u32));
    grid.row_starts
        .iter()
        .copied()
        .zip(ends)
        .zip(grid.row_heights)
        .map(|((start, end), height)| {
            grid.widths[start as usize..end as usize]
                .iter()
                .map(|width| (*width as i32, height as i32))
                .collect()
        })
        .collect()
}

/// The layout math: how many square tiles of about `target` px fit across
/// `width`, and the size that makes them span it exactly, gaps included.
///
/// The count is rounded to the nearest whole column, so a tile never ends up
/// more than half a column off the zoom level asked for.
pub(crate) fn plan_grid(width: i32, target: i32) -> (usize, i32) {
    let width = width.max(1);
    let target = target.clamp(ROW_MIN, ROW_MAX);
    let columns = (f64::from(width + TILE_GAP) / f64::from(target + TILE_GAP)).round() as i32;
    let columns = columns.max(1);
    let size = ((width - TILE_GAP * (columns - 1)) / columns).max(1);
    (columns as usize, size)
}

/// The width the grid is laid out to: the viewport's width, less a couple of
/// px so a rounding error can't push a row into a horizontal overflow.
/// Falls back to a sane guess before the first allocation.
pub(crate) fn gallery_width(ui: &Rc<Ui>) -> i32 {
    match ui.gallery.width.get() {
        0 => 900,
        w => (w - 2).max(ROW_MIN),
    }
}

/// One photo tile: a fixed-size button wrapping the thumbnail, with the capture
/// time revealed on hover over a bottom scrim. A button (rather than a bare
/// picture) so the tile is focusable, keyboard-activatable and gets hover feedback
/// for free.
///
/// The picture sits in an overlay over a placeholder, so a tile is never a hole:
/// until the thumbnail lands it shows a dim card, and a photo that can never have
/// one keeps an image glyph instead of an empty rectangle.
///
/// A fast scroll binds hundreds of rows, so a tile is built once and then
/// rebound to whichever photo its row shows next: [`TileWidget::bind`] only
/// swaps what it shows, and its handlers read the photo it shows now.
pub(crate) struct TileWidget {
    pub(crate) button: gtk4::Button,
    picture: gtk4::Picture,
    placeholder: gtk4::Image,
    caption: gtk4::Label,
    video: gtk4::Image,
    favorite: gtk4::Image,
    group: gtk4::Label,
    check: gtk4::Image,
    photo: Rc<RefCell<Option<PhotoItem>>>,
}

impl TileWidget {
    pub(crate) fn new(ui: &Rc<Ui>) -> Self {
        let picture = gtk4::Picture::builder()
            // Cover fills the tile: a tile at the photo's own shape shows it
            // whole, and a square tile or a clamped panorama crops it. Contain
            // would letterbox it, and the bars would read as gaps in the
            // sheet. The expands are what make the picture take the whole
            // overlay.
            .content_fit(gtk4::ContentFit::Cover)
            .can_shrink(true)
            .hexpand(true)
            .vexpand(true)
            .build();
        // Zoomed on hover by the stylesheet; the tile clips the overflow.
        picture.add_css_class("photo-thumb");

        let placeholder = gtk4::Image::builder()
            .icon_name("pdfs-photos-symbolic")
            .pixel_size(24)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        placeholder.add_css_class("photo-placeholder");

        // The capture time, on a gradient that only exists while the pointer
        // is over the tile — legible over any photo, invisible the rest of the
        // time.
        let caption = gtk4::Label::builder()
            // Fill horizontally so the scrim spans the tile; the text itself
            // stays left-aligned inside it.
            .halign(gtk4::Align::Fill)
            .valign(gtk4::Align::End)
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        caption.add_css_class("photo-caption");

        // A video reads as a video at a glance: a play glyph centred over the
        // poster thumbnail. Kept above the caption scrim so it stays legible
        // on hover.
        let video = gtk4::Image::builder()
            .icon_name("media-playback-start-symbolic")
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        video.add_css_class("photo-video-badge");

        // A shot stored as more than one file says so, in the corner the
        // caption does not use.
        let group = gtk4::Label::builder()
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::Start)
            .build();
        group.add_css_class("photo-group-badge");

        // A favorite says so in the corner nothing else uses.
        let favorite = gtk4::Image::builder()
            .icon_name("starred-symbolic")
            .pixel_size(14)
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::End)
            .margin_end(6)
            .margin_bottom(6)
            .can_target(false)
            .build();
        favorite.add_css_class("photo-favorite-badge");

        let check = gtk4::Image::builder()
            .pixel_size(16)
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Start)
            .margin_start(6)
            .margin_top(6)
            .build();
        check.add_css_class("photo-check");

        let overlay = gtk4::Overlay::new();
        overlay.set_child(Some(&placeholder));
        overlay.add_overlay(&picture);
        overlay.add_overlay(&caption);
        overlay.add_overlay(&video);
        overlay.add_overlay(&group);
        overlay.add_overlay(&favorite);
        overlay.add_overlay(&check);

        let button = gtk4::Button::builder().child(&overlay).build();
        button.add_css_class("photo-tile");
        button.add_css_class("flat");
        // Clip the thumbnail to the tile's rounded corners.
        button.set_overflow(gtk4::Overflow::Hidden);

        let photo: Rc<RefCell<Option<PhotoItem>>> = Rc::default();
        let uid = {
            let photo = photo.clone();
            move || photo.borrow().as_ref().map(|p| p.uid.clone())
        };

        // Ctrl or Shift on a plain click starts a selection — the gesture
        // people already use for picking things, without having to find the
        // Select button first. Ctrl picks one photo; Shift picks everything
        // from the last photo clicked to this one, as in a file manager.
        // The button reports that click as well: `picked` has it ignored, or
        // the photo would be dropped from the selection again, or open.
        let picked = Rc::new(Cell::new(false));
        let modifier = gtk4::GestureClick::new();
        modifier.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let ui_modifier = ui.clone();
        let modifier_uid = uid.clone();
        let picks = picked.clone();
        modifier.connect_pressed(move |gesture, _, _, _| {
            picks.set(false);
            let state = gesture.current_event_state();
            let shift = state.contains(gtk4::gdk::ModifierType::SHIFT_MASK);
            if !shift && !state.contains(gtk4::gdk::ModifierType::CONTROL_MASK) {
                return;
            }
            let Some(uid) = modifier_uid() else {
                return;
            };
            gesture.set_state(gtk4::EventSequenceState::Claimed);
            picks.set(true);
            set_selection_mode(&ui_modifier, true);
            let anchor = ui_modifier.gallery.select_anchor.borrow().clone();
            match anchor {
                Some(anchor) if shift => {
                    let base = ui_modifier.gallery.selected.borrow().clone();
                    select_range(&ui_modifier, &anchor, &uid, &base);
                }
                _ => toggle_selected(&ui_modifier, &uid),
            }
        });
        button.add_controller(modifier);

        let context = gtk4::GestureClick::builder().button(3).build();
        let ui_context = ui.clone();
        let context_photo = photo.clone();
        context.connect_pressed(move |gesture, _, x, y| {
            let Some(photo) = context_photo.borrow().clone() else {
                return;
            };
            gesture.set_state(gtk4::EventSequenceState::Claimed);
            if let Some(anchor) = gesture.widget().and_downcast::<gtk4::Button>() {
                show_photo_menu(&ui_context, &photo, &anchor, x, y);
            }
        });
        button.add_controller(context);

        // A picked photo drags out, with the rest of the selection, into a
        // file manager or any app that takes files. A drag from anywhere else
        // selects instead (see `wire_drag_select`).
        let drag_out = gtk4::DragSource::new();
        drag_out.set_actions(gtk4::gdk::DragAction::COPY);
        let ui_drag = ui.clone();
        let drag_uid = uid.clone();
        drag_out.connect_prepare(move |source, x, y| {
            let photos = dragged_photos(&ui_drag, &drag_uid()?)?;
            if let Some(tile) = source.widget() {
                let icon = gtk4::WidgetPaintable::new(Some(&tile));
                source.set_icon(Some(&icon), x as i32, y as i32);
            }
            Some(PhotoDrag::new(ui_drag.dirs.control_socket(), photos).upcast())
        });
        button.add_controller(drag_out);

        // A tile opens in the in-app lightbox, which plays a video in place.
        // In selection mode a tile picks instead of opening: the lightbox is
        // one Escape away.
        let ui_open = ui.clone();
        button.connect_clicked(move |_| {
            let Some(uid) = uid() else {
                return;
            };
            if picked.replace(false) {
                return;
            }
            if ui_open.gallery.selecting.get() {
                toggle_selected(&ui_open, &uid);
            } else {
                open_photo_viewer(&ui_open, uid);
            }
        });

        Self {
            button,
            picture,
            placeholder,
            caption,
            video,
            favorite,
            group,
            check,
            photo,
        }
    }

    /// Show `tile` in place of whatever the widget showed before.
    pub(crate) fn bind(&self, ui: &Rc<Ui>, tile: &Tile) {
        self.button.set_size_request(tile.width, tile.height);
        self.picture.set_paintable(None::<&gtk4::gdk::Paintable>);
        self.mark(tile);
        want_thumb(ui, &tile.photo, &self.picture);
    }

    /// Show `tile`, of the photo the widget shows already. The picture stays,
    /// unless it was still missing.
    fn redraw(&self, ui: &Rc<Ui>, tile: &Tile) {
        self.mark(tile);
        if self.picture.paintable().is_none() {
            ui.gallery
                .release_thumb(&tile.photo.uid, |picture| picture == &self.picture);
            want_thumb(ui, &tile.photo, &self.picture);
        }
    }

    /// Everything a tile says about its photo, over the picture.
    fn mark(&self, tile: &Tile) {
        // Under a day heading the clock time is enough; under a month or a
        // year the day is what the heading no longer says.
        self.caption.set_label(&match tile.grouping {
            Grouping::Day => short_capture_time(tile.photo.capture_time),
            Grouping::Month | Grouping::Year => short_capture_date(tile.photo.capture_time),
        });

        // Zoomed out, the play glyph shrinks with the tile so it marks the
        // video without covering it.
        let small = tile.grouping != Grouping::Day;
        let video = tile.photo.kind == PhotoKind::Video;
        self.video.set_visible(video);
        self.placeholder.set_icon_name(Some(if video {
            "video-x-generic-symbolic"
        } else {
            "pdfs-photos-symbolic"
        }));
        self.favorite
            .set_visible(tile.photo.favorite && tile.grouping != Grouping::Year);
        self.video.set_pixel_size(if small { 12 } else { 28 });
        set_css_class(&self.video, "photo-video-badge-small", small);

        // "RAW" is the useful word when one of the shot's files is a raw file
        // — that is what the person wants to find — and a plain count covers
        // the rest (a live photo, a burst). Only the Day zoom shows it: on the
        // smaller Month and Year tiles a badge on every raw+JPEG shot turns
        // the grid into noise.
        let grouped = tile.photo.has_raw || tile.photo.group_size > 1;
        self.group
            .set_visible(grouped && tile.grouping == Grouping::Day);
        if tile.photo.has_raw {
            // Translators: badge on a photo tile whose shot includes a raw camera file.
            self.group.set_label(&gettext("RAW"));
        } else {
            self.group.set_label(&tile.photo.group_size.to_string());
        }

        // Selection mode marks every tile, picked or not: a check that only
        // appears once a photo is chosen leaves the user guessing what else is
        // clickable.
        self.check.set_visible(tile.selecting);
        self.check.set_icon_name(Some(if tile.selected {
            "checkbox-checked-symbolic"
        } else {
            "checkbox-symbolic"
        }));
        set_css_class(&self.check, "photo-check-on", tile.selected);
        set_css_class(&self.button, "photo-tile-selected", tile.selected);

        *self.photo.borrow_mut() = Some(tile.photo.clone());
    }

    /// Give up the claim on the thumbnail of the photo shown last, so it
    /// cannot land in this widget once it shows another one.
    pub(crate) fn release(&self, ui: &Rc<Ui>) {
        let Some(photo) = self.photo.borrow_mut().take() else {
            return;
        };
        ui.gallery
            .release_thumb(&photo.uid, |picture| picture == &self.picture);
    }
}

/// The photos a drag that starts on `uid` carries out: the whole selection,
/// in timeline order, as uid and name. `None` unless `uid` is picked.
fn dragged_photos(ui: &Rc<Ui>, uid: &str) -> Option<Vec<(String, Option<String>)>> {
    let selected = ui.gallery.selected.borrow();
    if !ui.gallery.selecting.get() || !selected.contains(uid) {
        return None;
    }
    let model = &ui.gallery.model;
    let photos: Vec<(String, Option<String>)> = (0..model.n_items())
        .filter_map(|index| model.item(index).and_downcast::<BoxedAnyObject>())
        .map(|boxed| boxed.borrow::<PhotoItem>().clone())
        .filter(|photo| selected.contains(&photo.uid))
        .map(|photo| (photo.uid, photo.name))
        .collect();
    (!photos.is_empty()).then_some(photos)
}

/// Add or remove one CSS class, for widgets that are rebound rather than
/// rebuilt.
fn set_css_class(widget: &impl IsA<gtk4::Widget>, class: &str, on: bool) {
    if on {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

/// Enter or leave selection mode, repainting the tiles so their checkboxes
/// appear or go. Leaving drops the selection: a hidden selection that a later
/// Delete would act on is a trap.
pub(crate) fn set_selection_mode(ui: &Rc<Ui>, selecting: bool) {
    if ui.gallery.selecting.get() == selecting {
        return;
    }
    ui.gallery.selecting.set(selecting);
    if !selecting {
        ui.gallery.selected.borrow_mut().clear();
        ui.gallery.select_anchor.borrow_mut().take();
    }
    sync_header(ui);
    sync_selection_bar(ui);
    repaint_gallery(ui);
}

/// Pick or unpick one photo.
fn toggle_selected(ui: &Rc<Ui>, uid: &str) {
    {
        let mut selected = ui.gallery.selected.borrow_mut();
        if !selected.remove(uid) {
            selected.insert(uid.to_string());
        }
    }
    *ui.gallery.select_anchor.borrow_mut() = Some(uid.to_string());
    sync_selection_bar(ui);
    repaint_gallery(ui);
}

/// Make the selection `base` plus every loaded photo from `from` to `to`, in
/// either direction. `base` rather than the live selection, so a drag that
/// sweeps back over photos it picked gives them up again.
fn select_range(ui: &Rc<Ui>, from: &str, to: &str, base: &HashSet<String>) {
    let model = &ui.gallery.model;
    let (Some(a), Some(b)) = (find_photo_index(model, from), find_photo_index(model, to)) else {
        return;
    };
    let mut selected = base.clone();
    for index in a.min(b)..=a.max(b) {
        if let Some(boxed) = model.item(index).and_downcast::<BoxedAnyObject>() {
            selected.insert(boxed.borrow::<PhotoItem>().uid.clone());
        }
    }
    if *ui.gallery.selected.borrow() == selected {
        return;
    }
    *ui.gallery.selected.borrow_mut() = selected;
    sync_selection_bar(ui);
    repaint_gallery(ui);
}

/// A drag-select in progress (see [`wire_drag_select`]).
#[derive(Default)]
struct DragSelect {
    /// Whether the drag has moved far enough to be selecting. Until then it
    /// may still turn out to be a click on a tile.
    active: bool,
    /// The selection as it was when the drag began.
    base: HashSet<String>,
    /// The photo the drag started on, or the first one it crossed.
    anchor: Option<String>,
    /// Where the drag started and where the pointer is now, in the list's
    /// coordinates.
    start: (f64, f64),
    pointer: (f64, f64),
    /// The edge autoscroll, while the pointer is near the top or bottom.
    scroll: Option<glib::SourceId>,
    /// The drag started on a picked photo, so it carries the selection out
    /// of the app rather than selecting.
    out: bool,
}

/// Dragging across the timeline selects every photo from where the drag
/// started to where the pointer is, scrolling when the pointer nears an edge.
///
/// The gesture sits on the list in the capture phase and only claims the
/// pointer once it has moved past the drag threshold, so a plain click still
/// reaches the tile and opens the photo.
fn wire_drag_select(ui: &Rc<Ui>) {
    let drag = gtk4::GestureDrag::builder()
        .button(gtk4::gdk::BUTTON_PRIMARY)
        .propagation_phase(gtk4::PropagationPhase::Capture)
        .build();
    let state = Rc::new(RefCell::new(DragSelect::default()));

    let state_begin = state.clone();
    let ui_begin = ui.clone();
    drag.connect_drag_begin(move |gesture, x, y| {
        let mut drag = state_begin.borrow_mut();
        if let Some(source) = drag.scroll.take() {
            source.remove();
        }
        let out = ui_begin.gallery.selecting.get()
            && tile_at(&ui_begin, x, y)
                .is_some_and(|uid| ui_begin.gallery.selected.borrow().contains(&uid));
        *drag = DragSelect {
            start: (x, y),
            pointer: (x, y),
            out,
            ..DragSelect::default()
        };
        // Denying ends the gesture at once, and its end handler takes the
        // state too (`docs/BUGS.md` B492).
        drop(drag);
        // Left to the tile's own drag source.
        if out {
            gesture.set_state(gtk4::EventSequenceState::Denied);
        }
    });

    let ui_update = ui.clone();
    let state_update = state.clone();
    drag.connect_drag_update(move |gesture, dx, dy| {
        if state_update.borrow().out {
            return;
        }
        let (sx, sy) = state_update.borrow().start;
        state_update.borrow_mut().pointer = (sx + dx, sy + dy);
        if !state_update.borrow().active {
            let threshold = gtk4::Settings::default()
                .map_or(8, |settings| settings.gtk_dnd_drag_threshold())
                as f64;
            if dx.hypot(dy) < threshold {
                return;
            }
            gesture.set_state(gtk4::EventSequenceState::Claimed);
            let anchor = tile_at(&ui_update, sx, sy);
            set_selection_mode(&ui_update, true);
            let mut drag = state_update.borrow_mut();
            drag.active = true;
            drag.base = ui_update.gallery.selected.borrow().clone();
            drag.anchor = anchor;
        }
        sweep_drag(&ui_update, &state_update);
        autoscroll_drag(&ui_update, &state_update);
    });

    let ui_end = ui.clone();
    let state_end = state;
    drag.connect_drag_end(move |_, _, _| {
        let mut drag = state_end.borrow_mut();
        if let Some(source) = drag.scroll.take() {
            source.remove();
        }
        if drag.active
            && let Some(anchor) = drag.anchor.take()
        {
            *ui_end.gallery.select_anchor.borrow_mut() = Some(anchor);
        }
        drag.active = false;
    });
    ui.gallery.list.add_controller(drag);
}

/// Select from the drag's anchor to the photo under the pointer.
fn sweep_drag(ui: &Rc<Ui>, state: &Rc<RefCell<DragSelect>>) {
    let (x, y) = state.borrow().pointer;
    // Past an edge, the pointer is over the row at that edge: that row is
    // what is scrolling into view under it.
    let height = f64::from(ui.gallery.list.height());
    let Some(current) = tile_at(ui, x, y.clamp(0.0, (height - 1.0).max(0.0))) else {
        return;
    };
    let (anchor, base) = {
        let mut drag = state.borrow_mut();
        let anchor = drag.anchor.get_or_insert_with(|| current.clone()).clone();
        (anchor, std::mem::take(&mut drag.base))
    };
    select_range(ui, &anchor, &current, &base);
    state.borrow_mut().base = base;
}

/// Scroll while a drag-select's pointer is near the top or bottom edge, faster
/// the closer it gets, re-sweeping as rows move under it.
fn autoscroll_drag(ui: &Rc<Ui>, state: &Rc<RefCell<DragSelect>>) {
    if state.borrow().scroll.is_some() {
        return;
    }
    if drag_scroll_speed(ui, state.borrow().pointer.1) == 0.0 {
        return;
    }
    let ui_tick = ui.clone();
    let state_tick = state.clone();
    let source = glib::timeout_add_local(DRAG_SCROLL_TICK, move || {
        let speed = drag_scroll_speed(&ui_tick, state_tick.borrow().pointer.1);
        let adjustment = ui_tick.gallery.list.vadjustment();
        let (Some(adjustment), true) = (adjustment, speed != 0.0) else {
            state_tick.borrow_mut().scroll.take();
            return glib::ControlFlow::Break;
        };
        let top = adjustment.upper() - adjustment.page_size();
        adjustment.set_value((adjustment.value() + speed).clamp(adjustment.lower(), top));
        sweep_drag(&ui_tick, &state_tick);
        glib::ControlFlow::Continue
    });
    state.borrow_mut().scroll = Some(source);
}

/// Pixels per tick a drag at height `y` scrolls the timeline by: negative near
/// the top, positive near the bottom, zero in between.
fn drag_scroll_speed(ui: &Rc<Ui>, y: f64) -> f64 {
    let height = f64::from(ui.gallery.list.height());
    let depth = if y < DRAG_EDGE {
        y - DRAG_EDGE
    } else if y > height - DRAG_EDGE {
        y - (height - DRAG_EDGE)
    } else {
        return 0.0;
    };
    (depth / DRAG_EDGE).clamp(-1.0, 1.0) * DRAG_SCROLL_STEP
}

/// The photo under `(x, y)`, in the list's coordinates: the tile of the row at
/// that height whose left edge is the last one at or before `x`. `None` over
/// a heading or a gap between rows.
fn tile_at(ui: &Rc<Ui>, x: f64, y: f64) -> Option<String> {
    let list = &ui.gallery.list;
    let (position, row) = ui
        .gallery
        .bound
        .borrow()
        .iter()
        .find_map(|(position, bound)| {
            let anchor = &bound.anchor;
            let row = &bound.widget;
            anchor.as_ref()?;
            let rect = row.compute_bounds(list)?;
            let (top, bottom) = (f64::from(rect.y()), f64::from(rect.y() + rect.height()));
            (row.is_mapped() && y >= top && y < bottom).then(|| (*position, row.clone()))
        })?;
    let mut index = 0;
    let mut child = row.first_child();
    let mut i = 0;
    while let Some(tile) = child {
        if tile
            .compute_bounds(list)
            .is_some_and(|rect| x >= f64::from(rect.x()))
        {
            index = i;
        }
        i += 1;
        child = tile.next_sibling();
    }
    let item = ui.gallery.groups.item(position)?;
    let boxed = item.downcast_ref::<BoxedAnyObject>()?;
    match &*boxed.borrow::<GalleryRow>() {
        GalleryRow::Tiles { tiles, .. } => tiles.get(index).map(|tile| tile.photo.uid.clone()),
        GalleryRow::Memories | GalleryRow::Heading(_) => None,
    }
}

/// Reflect the selection in the bar above the grid.
fn sync_selection_bar(ui: &Rc<Ui>) {
    let selection = &ui.gallery.selection;
    let count = ui.gallery.selected.borrow().len();
    selection.title.set_title(&match count {
        0 => gettext("Select photos"),
        // Translators: {n} is how many items are selected: files and folders in My Files, photos here.
        n => ngettext_f("{n} selected", "{n} selected", n as u64, &[]),
    });
    for button in [
        &selection.favorite,
        &selection.album,
        &selection.remove,
        &selection.save,
        &selection.trash,
    ] {
        button.set_sensitive(count > 0);
    }
    // Favorite stars the selection, or unstars it once every photo is one.
    let all_favorite = count > 0
        && photos_by_uid(ui, &ui.gallery.selected.borrow())
            .iter()
            .all(|p| p.favorite);
    selection.favorite.set_icon_name(if all_favorite {
        "non-starred-symbolic"
    } else {
        "starred-symbolic"
    });
    selection.favorite.set_tooltip_text(Some(&if all_favorite {
        gettext("Remove from Favorites")
    } else {
        gettext("Add to Favorites")
    }));
}

/// How many files the selected tiles stand for. A tile whose photo the model no
/// longer holds counts as one, which is what it looks like on screen.
fn selected_file_count(ui: &Rc<Ui>, uids: &[String]) -> usize {
    let wanted: HashSet<&str> = uids.iter().map(String::as_str).collect();
    let mut files = 0;
    for idx in 0..ui.gallery.model.n_items() {
        let Some(boxed) = ui.gallery.model.item(idx).and_downcast::<BoxedAnyObject>() else {
            continue;
        };
        let photo = boxed.borrow::<PhotoItem>();
        if wanted.contains(photo.uid.as_str()) {
            files += photo.group_size.max(1) as usize;
        }
    }
    files.max(uids.len())
}

/// Confirm, then move every selected photo to Proton trash.
pub(crate) fn delete_selected(ui: &Rc<Ui>) {
    let uids: Vec<String> = ui.gallery.selected.borrow().iter().cloned().collect();
    confirm_trash_photos(ui, uids);
}

/// Confirm, then move the photos behind `uids` to Proton trash.
pub(crate) fn confirm_trash_photos(ui: &Rc<Ui>, uids: Vec<String>) {
    ask_trash_photos(ui, uids, None, || {});
}

/// [`confirm_trash_photos`] over `parent` rather than the main window, for
/// the photo viewer, which covers it. `before` runs once the user confirms,
/// before the photos go.
pub(crate) fn ask_trash_photos(
    ui: &Rc<Ui>,
    uids: Vec<String>,
    parent: Option<gtk4::Window>,
    before: impl Fn() + 'static,
) {
    if uids.is_empty() {
        return;
    }
    // A selected tile can stand for more than one file — a shot kept as RAW and
    // JPEG — and all of them go. The dialog says so rather than letting the user
    // find out from the trash.
    let files = selected_file_count(ui, &uids);
    let body = match (uids.len(), files) {
        (1, 1) => gettext("Move this photo to Trash?"),
        (1, files) => ngettext_f(
            "Move this photo to Trash? It is stored as {n} file.",
            "Move this photo to Trash? It is stored as {n} files.",
            files as u64,
            &[],
        ),
        (n, files) if files == n => ngettext_f(
            "Move {n} photo to Trash?",
            "Move {n} photos to Trash?",
            n as u64,
            &[],
        ),
        // Translators: {n} is how many photos are selected, {files} how many files they are stored as (always more than {n}).
        (n, files) => ngettext_f(
            "Move {n} photo to Trash? They are stored as {files} files.",
            "Move {n} photos to Trash? They are stored as {files} files.",
            n as u64,
            &[("files", &files.to_string())],
        ),
    };
    let dialog = adw::AlertDialog::builder()
        .heading(gettext("Move to Trash?"))
        .body(body)
        .build();
    dialog.add_response("cancel", &gettext("Cancel"));
    dialog.add_response("trash", &gettext("Move to Trash"));
    dialog.set_response_appearance("trash", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    let win = parent.or_else(|| ui_window(ui));
    let ui = ui.clone();
    dialog.connect_response(None, move |_, response| {
        if response == "trash" {
            before();
            trash_photos(&ui, uids.clone(), false);
        }
    });
    dialog.present(win.as_ref());
}

/// Move photos to Proton trash, taking them out of the grid straight away.
///
/// The removal is optimistic because the alternative — a grid that keeps showing
/// photos the user just deleted until a refresh lands — reads as a failure. What
/// the server refuses comes back, so the grid still ends up telling the truth,
/// and what succeeded is one Undo away for as long as the toast is up.
///
/// `files_only` trashes exactly `uids` and leaves the rest of their groups, for
/// the duplicate finder; otherwise each photo takes its whole group along.
pub(crate) fn trash_photos(ui: &Rc<Ui>, uids: Vec<String>, files_only: bool) {
    let removed = remove_photos(ui, &uids);
    set_selection_mode(ui, false);
    ui.busy_begin();
    let rx = spawn_request(
        ui.dirs.control_socket(),
        Request::TrashNodes {
            uids: uids.clone(),
            files_only,
        },
    );
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let reply = rx.recv().await;
        ui.busy_end();
        match reply {
            Ok(Ok(Response::Trashed { trashed, failed })) => {
                // Put back whatever stayed on the server, in its timeline
                // position rather than at the end.
                if !failed.is_empty() {
                    restore_photos(&ui, removed.refused(&failed));
                    let message = failed
                        .first()
                        .map(|f| f.message.clone())
                        .unwrap_or_else(|| gettext("The server refused."));
                    toast_error(
                        &ui,
                        &gettext("Some photos couldn't be moved to Trash"),
                        &message,
                    );
                }
                if trashed.is_empty() {
                    return;
                }
                let count = trashed.len();
                let message = ngettext_f(
                    "Moved {n} photo to Trash",
                    "Moved {n} photos to Trash",
                    count as u64,
                    &[],
                );
                toast_action(&ui, &message, &gettext("Undo"), move |ui| {
                    restore_uids(ui, trashed.clone(), count);
                    load_gallery(ui, false);
                });
            }
            Ok(Ok(Response::Error { message, kind })) => {
                restore_photos(&ui, removed);
                toast_failure(&ui, &gettext("Couldn't move to Trash"), &message, kind);
            }
            _ => {
                restore_photos(&ui, removed);
                toast_error(
                    &ui,
                    &gettext("Couldn't move to Trash"),
                    &gettext("The Proton Drive service didn't respond."),
                );
            }
        }
    });
}

/// Take photos out of the loaded model, returning them so a failure can put them
/// back.
pub(crate) fn remove_photos(ui: &Rc<Ui>, uids: &[String]) -> RemovedPhotos {
    let model = &ui.gallery.model;
    let mut removed = Vec::new();
    let mut index = 0;
    while index < model.n_items() {
        let item = model
            .item(index)
            .and_downcast::<BoxedAnyObject>()
            .map(|obj| obj.borrow::<PhotoItem>().clone());
        match item {
            Some(photo) if uids.contains(&photo.uid) => {
                model.remove(index);
                removed.push(photo);
            }
            _ => index += 1,
        }
    }
    repaint_gallery(ui);
    RemovedPhotos {
        photos: removed,
        listing: ui.gallery.listing.get(),
    }
}

/// Photos taken out of the grid before the server agreed to it.
#[derive(Clone)]
pub(crate) struct RemovedPhotos {
    photos: Vec<PhotoItem>,
    /// The [`GalleryState::listing`] they were taken out of.
    listing: u64,
}

impl RemovedPhotos {
    /// Those the server refused.
    pub(crate) fn refused(&self, failed: &[pdfs_core::control::TrashFailure]) -> Self {
        let refused = |photo: &&PhotoItem| failed.iter().any(|f| f.uid == photo.uid);
        RemovedPhotos {
            photos: self.photos.iter().filter(refused).cloned().collect(),
            listing: self.listing,
        }
    }
}

/// Put photos back into the loaded model, at their place in the timeline.
///
/// Not when the grid has been listed again since they were taken out. The new
/// listing has them if they belong in it, and it may be of another album.
pub(crate) fn restore_photos(ui: &Rc<Ui>, removed: RemovedPhotos) {
    if removed.listing != ui.gallery.listing.get() {
        return;
    }
    let model = &ui.gallery.model;
    for photo in removed.photos {
        // The timeline is newest first, so a photo belongs before the first
        // entry older than it.
        let at = (0..model.n_items())
            .find(|index| {
                model
                    .item(*index)
                    .and_downcast::<BoxedAnyObject>()
                    .is_some_and(|obj| obj.borrow::<PhotoItem>().capture_time < photo.capture_time)
            })
            .unwrap_or(model.n_items());
        model.insert(at, &BoxedAnyObject::new(photo));
    }
    repaint_gallery(ui);
}

/// Give `picture` its thumbnail: straight from the texture cache when it's there,
/// otherwise register the tile as waiting and get the thumbnail moving — decoding
/// it if the daemon already had it cached on disk, or asking the daemon for it.
///
/// This is what makes the gallery on-demand: only tiles the ListView actually
/// realises ever ask for an image.
pub(crate) fn want_thumb(ui: &Rc<Ui>, photo: &PhotoItem, picture: &gtk4::Picture) {
    let cached = ui.gallery.photo_tex.borrow().get(&photo.uid).cloned();
    if let Some(texture) = cached {
        picture.set_paintable(Some(&texture));
        ui.touch_texture(&photo.uid);
        return;
    }
    // No thumbnail will ever come for this one — not from the server, and not
    // from the daemon's own scaling of the file. The tile keeps its placeholder
    // glyph, and stays clickable: the full photo may still open fine.
    if ui.gallery.photo_nothumb.borrow().contains(&photo.uid) {
        return;
    }

    ui.gallery.await_thumb(&photo.uid, picture);

    let mut decode = ui.gallery.decode_queue.borrow_mut();
    if decode.iter().any(|(uid, _)| uid == &photo.uid)
        || ui.gallery.decode_inflight.borrow().contains(&photo.uid)
        || ui.gallery.thumb_inflight.borrow().contains(&photo.uid)
    {
        return;
    }
    if let Some(path) = &photo.thumb_path {
        decode.push_back((photo.uid.clone(), path.clone()));
        drop(decode);
        schedule_decode(ui);
    } else {
        let mut queue = ui.gallery.thumb_queue.borrow_mut();
        if !queue.contains(&photo.uid) {
            queue.push_back(photo.uid.clone());
        }
    }
}

/// Come back for thumbnails the daemon is still generating — it is downloading
/// each photo's full file to scale it, which takes far longer than a batch. The
/// tiles keep their placeholder until then, and a tile that has scrolled away is
/// dropped by [`flush_thumbs`] like any other queued uid.
pub(crate) fn retry_pending_thumbs(ui: &Rc<Ui>, uids: Vec<String>) {
    let ui = ui.clone();
    let generation = ui.gallery.thumb_generation.get();
    glib::timeout_add_local_once(THUMB_RETRY, move || {
        if generation != ui.gallery.thumb_generation.get() {
            return;
        }
        {
            let mut queue = ui.gallery.thumb_queue.borrow_mut();
            for uid in uids {
                if !queue.contains(&uid) {
                    queue.push_back(uid);
                }
            }
        }
        schedule_thumbs(&ui);
    });
}

/// Ask the daemon for the queued thumbnails after a short pause, so a fast scroll
/// coalesces into one batch per settle rather than one per row it flew past.
pub(crate) fn schedule_thumbs(ui: &Rc<Ui>) {
    if ui.gallery.thumb_queue.borrow().is_empty() || !ui.gallery.thumb_inflight.borrow().is_empty()
    {
        return;
    }
    if let Some(id) = ui.gallery.thumb_source.borrow_mut().take() {
        id.remove();
    }
    let ui_flush = ui.clone();
    let source = glib::timeout_add_local_once(THUMB_DEBOUNCE, move || {
        ui_flush.gallery.thumb_source.borrow_mut().take();
        flush_thumbs(&ui_flush);
    });
    *ui.gallery.thumb_source.borrow_mut() = Some(source);
}

/// Send one [`Request::PhotoThumbs`] batch for the tiles on screen, topped up
/// with the tiles just beyond them.
///
/// Drop queued tiles that are offscreen. The prefetch step then fills spare
/// room in a visible batch with tiles ahead of the viewport.
pub(crate) fn flush_thumbs(ui: &Rc<Ui>) {
    if !ui.gallery.thumb_inflight.borrow().is_empty() {
        return;
    }
    let uids: Vec<String> = {
        let mut queue = ui.gallery.thumb_queue.borrow_mut();
        let wanted = ui.gallery.thumb_wanted.borrow();
        let map_covers = ui.gallery.map_covers.borrow();
        let cached = ui.gallery.photo_tex.borrow();
        queue.retain(|uid| {
            (map_covers.contains(uid)
                || wanted
                    .get(uid)
                    .is_some_and(|tiles| tiles.iter().any(WidgetExt::is_mapped)))
                && !cached.contains_key(uid)
        });
        let take = queue.len().min(THUMB_BATCH);
        queue.drain(..take).collect()
    };
    let uids = prefetch_thumbs(ui, uids);
    if uids.is_empty() {
        return;
    }

    ui.gallery
        .thumb_inflight
        .borrow_mut()
        .extend(uids.iter().cloned());
    let generation = ui.gallery.thumb_generation.get();
    let rx = spawn_request(ui.dirs.control_socket(), Request::PhotoThumbs { uids });
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let result = rx.recv().await;
        ui.gallery.thumb_inflight.borrow_mut().clear();
        if generation != ui.gallery.thumb_generation.get() {
            schedule_thumbs(&ui);
            return;
        }
        match result {
            Ok(Ok(Response::Thumbs { items })) => {
                let mut decode = ui.gallery.decode_queue.borrow_mut();
                let mut nothumb = ui.gallery.photo_nothumb.borrow_mut();
                let mut pending = Vec::new();
                for item in items {
                    match item.path {
                        Some(path) => decode.push_back((item.uid, path)),
                        // The daemon is making this one itself, from the photo's
                        // full file — that takes a download, so come back for it.
                        None if item.pending => pending.push(item.uid),
                        // No thumbnail exists and none can be made: remember that,
                        // so scrolling past the tile doesn't re-ask forever.
                        None => {
                            nothumb.insert(item.uid);
                        }
                    }
                }
                drop((decode, nothumb));
                schedule_decode(&ui);
                if !pending.is_empty() {
                    retry_pending_thumbs(&ui, pending);
                }
            }
            // A thumbnail that doesn't arrive is not worth a toast — the tile just
            // stays a placeholder, and the next scroll past it tries again.
            Ok(Ok(Response::Error { message, .. })) => {
                tracing::debug!("photo thumbs failed: {message}")
            }
            Ok(Ok(_)) | Ok(Err(_)) | Err(_) => tracing::debug!("photo thumbs: no reply"),
        }
        // Whatever the batch did, more tiles may have queued up behind it.
        schedule_thumbs(&ui);
    });
}

/// Top a batch up with the photos just past the rows on screen, in the direction
/// the timeline is being scrolled.
///
/// A tile that starts its fetch when it is bound is a tile that shows a
/// placeholder for as long as the round trip takes. Warming the next screen is
/// what makes a steady scroll look like it already has the photos.
fn prefetch_thumbs(ui: &Rc<Ui>, mut batch: Vec<String>) -> Vec<String> {
    if batch.is_empty() || batch.len() >= THUMB_BATCH {
        return batch;
    }
    let bound = ui.gallery.bound.borrow();
    let (Some(first), Some(last)) = (bound.keys().next(), bound.keys().next_back()) else {
        return batch;
    };
    let rows = &ui.gallery.groups;
    let ahead: Box<dyn Iterator<Item = u32>> = if ui.gallery.scrolling_down.get() {
        Box::new(last.saturating_add(1)..rows.n_items())
    } else {
        Box::new((0..*first).rev())
    };
    drop(bound);

    let cached = ui.gallery.photo_tex.borrow();
    let nothumb = ui.gallery.photo_nothumb.borrow();
    let queue = ui.gallery.thumb_queue.borrow();
    let mut warmed = 0;
    for index in ahead {
        if warmed >= THUMB_PREFETCH || batch.len() >= THUMB_BATCH {
            break;
        }
        let Some(obj) = rows.item(index).and_downcast::<BoxedAnyObject>() else {
            continue;
        };
        let GalleryRow::Tiles { tiles, .. } = &*obj.borrow::<GalleryRow>() else {
            continue;
        };
        for tile in tiles {
            let uid = &tile.photo.uid;
            // A photo the daemon already handed us a path for is decoded, not
            // fetched, and one that can never have a thumbnail is neither.
            if tile.photo.thumb_path.is_some() || cached.contains_key(uid) || nothumb.contains(uid)
            {
                continue;
            }
            if batch.contains(uid) || queue.contains(uid) {
                continue;
            }
            warmed += 1;
            if batch.len() == THUMB_BATCH {
                break;
            }
            batch.push(uid.clone());
        }
    }
    batch
}

/// Decode queued thumbnails into textures on worker threads, a few at a time,
/// and hand each finished texture to the tiles still waiting for it.
///
/// Decoding a JPEG takes milliseconds; four of them per idle pass on the GTK
/// thread were enough to stutter a scroll. The main thread now only picks the
/// next batch (visible tiles first) and paints what comes back. A batch that
/// lands after the timeline was reset is dropped, and a tile that was rebound
/// or unbound meanwhile is no longer in [`GalleryState::thumb_wanted`], so it
/// is not painted. [`GalleryState::decode_idle`] is the "decoder running"
/// guard.
pub(crate) fn schedule_decode(ui: &Rc<Ui>) {
    if ui.gallery.decode_idle.get() || ui.gallery.decode_queue.borrow().is_empty() {
        return;
    }
    ui.gallery.decode_idle.set(true);

    let ui = ui.clone();
    glib::spawn_future_local(async move {
        loop {
            let batch = next_decode_batch(&ui);
            if batch.is_empty() {
                break;
            }
            let generation = ui.gallery.thumb_generation.get();
            ui.gallery
                .decode_inflight
                .borrow_mut()
                .extend(batch.iter().map(|(uid, _)| uid.clone()));
            // All of the batch decodes at once, on the worker pool; the results
            // are collected in the order they were picked.
            let jobs: Vec<_> = batch
                .into_iter()
                .map(|(uid, path)| {
                    let job = gio::spawn_blocking({
                        let path = path.clone();
                        move || gtk4::gdk::Texture::from_filename(&path)
                    });
                    (uid, path, job)
                })
                .collect();
            for (uid, path, job) in jobs {
                let decoded = job.await;
                ui.gallery.decode_inflight.borrow_mut().remove(&uid);
                if generation != ui.gallery.thumb_generation.get() {
                    continue;
                }
                let texture = match decoded {
                    Ok(Ok(texture)) => texture,
                    Ok(Err(e)) => {
                        tracing::debug!("cannot decode thumbnail {path}: {e}");
                        ui.gallery.photo_nothumb.borrow_mut().insert(uid);
                        continue;
                    }
                    Err(_) => {
                        tracing::debug!("thumbnail decoder for {path} panicked");
                        ui.gallery.photo_nothumb.borrow_mut().insert(uid);
                        continue;
                    }
                };
                if ui.gallery.photo_tex.borrow().contains_key(&uid) {
                    continue;
                }
                ui.store_texture(&uid, texture.clone());
                if ui.gallery.map_covers.borrow_mut().remove(&uid) {
                    ui.gallery.places.map.set_cover(&uid, &texture);
                }
                let waiting = ui.gallery.thumb_wanted.borrow_mut().remove(&uid);
                for picture in waiting.into_iter().flatten() {
                    picture.set_paintable(Some(&texture));
                }
            }
        }
        ui.gallery.decode_idle.set(false);
    });
}

/// Take the next few thumbnails to decode off the queue: the ones on screen
/// first, then in queue order, skipping tiles nobody waits for any more and
/// photos already decoded.
fn next_decode_batch(ui: &Rc<Ui>) -> Vec<(String, String)> {
    let mut queue = ui.gallery.decode_queue.borrow_mut();
    let wanted = ui.gallery.thumb_wanted.borrow();
    let cached = ui.gallery.photo_tex.borrow();
    let list = &ui.gallery.list;
    let visible = |uid: &str| {
        wanted.get(uid).is_some_and(|pictures| {
            pictures.iter().any(|picture| {
                if !picture.is_mapped() {
                    return false;
                }
                !picture.is_ancestor(list)
                    || picture.compute_bounds(list).is_some_and(|bounds| {
                        bounds.y() + bounds.height() > 0.0 && bounds.y() < list.height() as f32
                    })
            })
        })
    };
    let map_covers = ui.gallery.map_covers.borrow();
    queue.retain(|(uid, _)| {
        (wanted.contains_key(uid) || map_covers.contains(uid)) && !cached.contains_key(uid)
    });
    (0..DECODE_BATCH)
        .filter_map(|_| {
            queue
                .iter()
                .position(|(uid, _)| visible(uid))
                .and_then(|index| queue.remove(index))
                .or_else(|| queue.pop_front())
        })
        .collect()
}

/// Re-flow the sections on screen shortly. Debounced, because the triggers (a
/// window resize, a zoom step) arrive in floods and only the final state
/// matters.
pub(crate) fn schedule_relayout(ui: &Rc<Ui>) {
    if let Some(id) = ui.gallery.relayout_source.borrow_mut().take() {
        id.remove();
    }
    let ui_relayout = ui.clone();
    let source = glib::timeout_add_local_once(RELAYOUT_DEBOUNCE, move || {
        ui_relayout.gallery.relayout_source.borrow_mut().take();
        relayout_gallery(&ui_relayout);
    });
    *ui.gallery.relayout_source.borrow_mut() = Some(source);
}

/// Re-flow the timeline at the current width and zoom.
///
/// A different column count means different rows, so unlike the old
/// section-per-day model there is nothing to patch in place — the row model is
/// rebuilt. What that would cost the user is their scroll position, so the
/// topmost visible row's first photo is remembered, and the row that holds it
/// afterwards is put back at the same height in the viewport.
pub(crate) fn relayout_gallery(ui: &Rc<Ui>) {
    // At the very top there is nothing to hold on to: the first photo row sits
    // under a heading, and anchoring on it would scroll that heading away.
    if let Some(tick) = ui.gallery.align_tick.borrow_mut().take() {
        tick.remove();
    }
    let scroll = ui.gallery.list.vadjustment().map_or(0.0, |adj| adj.value());
    let anchor = (scroll >= 1.0).then(|| top_anchor(ui)).flatten();
    repaint_gallery(ui);
    let Some((anchor, offset)) = anchor else {
        return;
    };
    let Some(row) = row_of_photo(&ui.gallery, &anchor) else {
        return;
    };
    tracing::debug!(scroll, row, offset, "Restore Photos zoom anchor");
    // Scrolling to a row only brings it into view, anywhere in it; the rows
    // are laid out over the next frames, so the fine alignment follows them.
    ui.gallery
        .list
        .scroll_to(row, gtk4::ListScrollFlags::empty(), None);
    align_row(ui, row, offset);
}

/// How many frames [`align_row`] keeps correcting for: rows above the anchor
/// that the list only estimated get measured as they are realised.
const ALIGN_FRAMES: u32 = 4;

/// Scroll so the top of row `position` sits `offset` px below the top of the
/// viewport, re-checking for a few frames while the rows around it settle.
fn align_row(ui: &Rc<Ui>, position: u32, offset: f32) {
    if let Some(tick) = ui.gallery.align_tick.borrow_mut().take() {
        tick.remove();
    }
    let ui = ui.clone();
    let frames = Cell::new(0);
    let during_tick = ui.clone();
    let tick = ui.gallery.list.add_tick_callback(move |list, _| {
        let ui = &during_tick;
        frames.set(frames.get() + 1);
        let top = ui
            .gallery
            .bound
            .borrow()
            .get(&position)
            .filter(|row| {
                row.item
                    .upgrade()
                    .is_some_and(|item| item.position() == position)
            })
            .filter(|row| row.widget.is_mapped())
            .and_then(|row| row.widget.compute_bounds(list))
            .filter(|rect| rect.y() + rect.height() >= 0.0 && rect.y() <= list.height() as f32)
            .map(|rect| (rect.y(), rect.height()));
        if let (Some((top, height)), Some(adjustment)) = (top, list.vadjustment()) {
            let offset = offset.max(16.0_f32.min(height) - height);
            let delta = f64::from(top - offset);
            if delta.abs() >= 1.0 {
                adjustment.set_value(adjustment.value() + delta);
            }
        } else if frames.get() < ALIGN_FRAMES {
            list.scroll_to(position, gtk4::ListScrollFlags::NONE, None);
        }
        if frames.get() >= ALIGN_FRAMES {
            ui.gallery.align_tick.borrow_mut().take();
            schedule_visible_tiles(ui);
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
    *ui.gallery.align_tick.borrow_mut() = Some(tick);
}

/// Find the first photo row GTK actually hit-tests in the viewport. It can
/// keep other rows bound at an old allocation during scrolling or rebinding.
fn top_anchor(ui: &Rc<Ui>) -> Option<(String, f32)> {
    let list = &ui.gallery.list;
    let rows = ui.gallery.bound.borrow();
    let flags = gtk4::PickFlags::NON_TARGETABLE | gtk4::PickFlags::INSENSITIVE;
    for y in (1..list.height()).step_by(16) {
        let Some(hit) = list.pick(6.0, f64::from(y), flags) else {
            continue;
        };
        let row = rows.values().find(|row| {
            row.anchor.is_some()
                && (hit.is_ancestor(&row.widget) || row.widget.parent().as_ref() == Some(&hit))
        });
        if let Some(row) = row
            && let Some(rect) = row.widget.compute_bounds(list)
        {
            return row.anchor.clone().map(|uid| (uid, rect.y()));
        }
    }
    None
}

/// Scroll the grid just far enough to show photo `uid`, as the lightbox
/// closes: paging with the arrow keys may have left the grid far behind.
pub(crate) fn reveal_photo(ui: &Rc<Ui>, uid: &str) {
    if let Some(row) = row_of_photo(&ui.gallery, uid) {
        ui.gallery
            .list
            .scroll_to(row, gtk4::ListScrollFlags::NONE, None);
    }
}

/// Which row of the rendered model holds `uid`, if any.
fn row_of_photo(gallery: &GalleryState, uid: &str) -> Option<u32> {
    let (row, _) = *gallery.row_by_photo.borrow().get(uid)?;
    let position = row + memory_prefix(&gallery.groups);
    (position < gallery.groups.n_items()).then_some(position)
}

fn memory_prefix(store: &gio::ListStore) -> u32 {
    u32::from(
        store
            .item(0)
            .and_downcast::<BoxedAnyObject>()
            .is_some_and(|row| matches!(*row.borrow::<GalleryRow>(), GalleryRow::Memories)),
    )
}

/// Step the target row height by `delta` px and re-flow, clamped to the zoom
/// range.
pub(crate) fn zoom_gallery(ui: &Rc<Ui>, delta: i32) {
    set_gallery_tile(ui, ui.gallery.row_height.get() + delta);
}

/// Set the target row height (clamped) and re-flow the visible sections at it.
pub(crate) fn set_gallery_tile(ui: &Rc<Ui>, tile: i32) {
    let tile = tile.clamp(ROW_MIN, ROW_MAX);
    if tile == ui.gallery.row_height.get() {
        return;
    }
    ui.gallery.row_height.set(tile);
    save_photos_view(ui);
    schedule_relayout(ui);
}

/// Publish one model update, keeping the existing GTK objects for equal rows.
pub(crate) fn repaint_gallery(ui: &Rc<Ui>) {
    repaint_rows(ui, None);
}

fn repaint_rows(ui: &Rc<Ui>, append_from: Option<u32>) {
    let started = std::time::Instant::now();
    let gallery = &ui.gallery;
    let store = &gallery.groups;
    let width = gallery_width(ui);
    let layout = (width, gallery.row_height.get(), gallery.square.get());
    let memories = u32::from(shows_memories(ui));
    let tail = append_from
        .filter(|offset| {
            *offset == gallery.rendered_photos.get()
                && gallery.rendered_layout.get() == Some(layout)
        })
        .filter(|_| memory_prefix(store) == memories)
        .and_then(|offset| {
            (0..store.n_items()).rev().find_map(|index| {
                let item = store.item(index).and_downcast::<BoxedAnyObject>()?;
                match &*item.borrow::<GalleryRow>() {
                    GalleryRow::Heading(heading) => {
                        Some((index, offset.saturating_sub(heading.uids.len() as u32)))
                    }
                    _ => None,
                }
            })
        });
    let (first_row, first_photo) = tail.unwrap_or((0, 0));
    let mut rows = build_rows(ui, width, first_photo);
    if tail.is_none() && memories == 1 {
        rows.insert(0, GalleryRow::Memories);
    }
    gallery.rendered_layout.set(Some(layout));
    gallery.rendered_photos.set(gallery.model.n_items());

    {
        let mut index = gallery.row_by_photo.borrow_mut();
        if tail.is_none() {
            index.clear();
        }
        for (position, row) in rows.iter().enumerate() {
            if let GalleryRow::Tiles { tiles, .. } = row {
                let position = first_row + position as u32 - memories;
                index.extend(
                    tiles
                        .iter()
                        .map(|tile| (tile.photo.uid.clone(), (position, tile.photo.capture_time))),
                );
            }
        }
    }

    let before = store.n_items() - first_row;
    let after = rows.len() as u32;
    let mut matched = 0;
    let mut redrawn = Vec::new();
    let objects: Vec<_> = rows
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            if let Some(old) = store
                .item(first_row + index as u32)
                .and_downcast::<BoxedAnyObject>()
            {
                let same = row.same_as(&old.borrow::<GalleryRow>());
                // Replacing the rows on screen costs the list its place, so a
                // selection, which changes them all, is shown in the rows that
                // are there (`docs/BUGS.md` B491).
                let redraw =
                    !same && before == after && row.same_layout(&old.borrow::<GalleryRow>());
                if redraw {
                    redrawn.push(first_row + index as u32);
                    old.replace(row);
                } else if !same {
                    return (false, BoxedAnyObject::new(row));
                }
                matched += 1;
                return (true, old);
            }
            (false, BoxedAnyObject::new(row))
        })
        .collect();
    if before != after || matched != after {
        let prefix = objects.iter().take_while(|(same, _)| *same).count();
        let suffix = if before == after {
            objects[prefix..]
                .iter()
                .rev()
                .take_while(|(same, _)| *same)
                .count()
        } else {
            0
        };
        let update: Vec<_> = objects
            .into_iter()
            .skip(prefix)
            .take(after as usize - prefix - suffix)
            .map(|(_, row)| row)
            .collect();
        let planning_ms = started.elapsed().as_millis() as u64;
        store.splice(
            first_row + prefix as u32,
            before - (prefix + suffix) as u32,
            &update,
        );
        tracing::debug!(
            photos = gallery.rendered_photos.get(),
            layout_ms = started.elapsed().as_millis() as u64,
            planning_ms,
            bound_rows = gallery.bound.borrow().len(),
            first_photo,
            rows_before = before,
            rows_after = after,
            "Updated Photos rows"
        );
    }
    redraw_rows(ui, &redrawn);
}

/// Show what the rows at `positions` hold now in the widgets they already
/// have. A row that is not bound shows it when it is.
fn redraw_rows(ui: &Rc<Ui>, positions: &[u32]) {
    let rows: Vec<(gtk4::Box, BoxedAnyObject)> = {
        let bound = ui.gallery.bound.borrow();
        positions
            .iter()
            .filter_map(|position| {
                let widget = bound.get(position)?.widget.clone();
                let row = ui.gallery.groups.item(*position).and_downcast()?;
                Some((widget, row))
            })
            .collect()
    };
    let pools = ui.gallery.tile_pools.borrow();
    for (widget, row) in rows {
        match &*row.borrow::<GalleryRow>() {
            GalleryRow::Memories => {}
            GalleryRow::Heading(heading) => {
                while let Some(child) = widget.first_child() {
                    widget.remove(&child);
                }
                widget.append(&section_heading_widget(ui, heading));
            }
            // A row without tiles is too far off the screen to have any yet.
            GalleryRow::Tiles { tiles, .. } if widget.first_child().is_some() => {
                for (shown, tile) in pools.get(&widget).into_iter().flatten().zip(tiles) {
                    shown.redraw(ui, tile);
                }
            }
            GalleryRow::Tiles { .. } => {}
        }
    }
    drop(pools);
    if !positions.is_empty() {
        schedule_thumbs(ui);
    }
}

fn build_rows(ui: &Rc<Ui>, width: i32, first: u32) -> Vec<GalleryRow> {
    let mut rows = Vec::new();
    let grouping = grouping_for(ui.gallery.row_height.get());
    let selecting = ui.gallery.selecting.get();
    for group in group_photos_from(&ui.gallery.model, grouping, first) {
        let uids: Vec<String> = group.photos.iter().map(|photo| photo.uid.clone()).collect();
        let selected = selecting && {
            let picked = ui.gallery.selected.borrow();
            uids.iter().all(|uid| picked.contains(uid))
        };
        rows.push(GalleryRow::Heading(SectionHeading {
            label: group.heading.clone(),
            uids,
            selecting,
            selected,
        }));
        let grid = justify_rows(ui, &group.photos, width);
        let last_index = grid.len().saturating_sub(1);
        for (index, tiles) in grid.into_iter().enumerate() {
            rows.push(GalleryRow::Tiles {
                section: group.heading.clone(),
                tiles,
                last: index == last_index,
            });
        }
    }
    rows
}

/// "1,204 photos" under the page title.
pub(crate) fn update_gallery_subtitle(ui: &Rc<Ui>) {
    let loaded = ui.gallery.model.n_items() as usize;
    if loaded == 0 {
        ui.gallery.title.set_subtitle("");
    }
    // An album or a place counts what it holds, not how much of it has been
    // paged in — the subtitle would otherwise climb as the user scrolls.
    if ui.gallery.in_collection() {
        return;
    }
    // The noun tracks the active filter, so a Videos tab doesn't count "photos".
    let kind = ui.gallery.kind.get();
    // The whole library for this filter, not the page count — the subtitle sits
    // next to tabs carrying the same totals, and the two disagreeing reads as a
    // bug. A date jump or a filter is the exception: the counts are the
    // library's, not the filter's, so there the loaded count is the honest one.
    let narrowed = ui.gallery.range.get().is_some()
        || ui.gallery.favorites.get()
        || ui.gallery.not_in_album.get();
    let total = match (narrowed, ui.gallery.counts.get()) {
        (false, Some((photos, videos, raw))) => match kind {
            Some(PhotoKind::Photo) => photos,
            Some(PhotoKind::Video) => videos,
            Some(PhotoKind::Raw) => raw,
            None => photos + videos + raw,
        },
        _ => loaded,
    };
    if loaded == 0 {
        return;
    }
    let count = thousands(total);
    let args = [("count", count.as_str())];
    let n = total as u64;
    ui.gallery.title.set_subtitle(&match kind {
        // Translators: the Photos page subtitle, such as "12 videos".
        Some(PhotoKind::Video) => ngettext_f("{count} video", "{count} videos", n, &args),
        // Translators: the Photos page subtitle, such as "12 raw photos".
        Some(PhotoKind::Raw) => ngettext_f("{count} raw photo", "{count} raw photos", n, &args),
        // Translators: the Photos page subtitle, such as "1,204 photos".
        _ => ngettext_f("{count} photo", "{count} photos", n, &args),
    });
}

fn group_photos_from(model: &gio::ListStore, grouping: Grouping, first: u32) -> Vec<PhotoGroup> {
    let mut groups: Vec<PhotoGroup> = Vec::new();
    let mut previous = None;
    let timezone = glib::TimeZone::local();
    for i in first..model.n_items() {
        let Some(obj) = model.item(i) else { continue };
        let Some(boxed) = obj.downcast_ref::<BoxedAnyObject>() else {
            continue;
        };
        let photo = boxed.borrow::<PhotoItem>().clone();
        let day = glib::DateTime::from_unix_utc(photo.capture_time)
            .and_then(|timestamp| timestamp.to_timezone(&timezone))
            .ok();
        let period = day.as_ref().map(|date| match grouping {
            Grouping::Day => (date.year(), date.month(), date.day_of_month()),
            Grouping::Month => (date.year(), date.month(), 0),
            Grouping::Year => (date.year(), 0, 0),
        });
        if let Some(group) = groups.last_mut().filter(|_| previous == period) {
            group.photos.push(photo);
        } else {
            groups.push(PhotoGroup {
                heading: section_heading(photo.capture_time, grouping),
                photos: vec![photo],
            });
            previous = period;
        }
    }
    groups
}

/// Section heading for a capture time: "Today", "Yesterday", or the local date
/// when grouping by day; "June 2026" by month; "2026" by year.
pub(crate) fn section_heading(secs: i64, grouping: Grouping) -> String {
    let Ok(date) = glib::DateTime::from_unix_local(secs) else {
        return gettext("Unknown date");
    };
    match grouping {
        Grouping::Day => {}
        Grouping::Month => return month_label(date.year(), date.month()),
        Grouping::Year => return date.year().to_string(),
    }
    let same_day = |other: &glib::DateTime| {
        other.year() == date.year()
            && other.month() == date.month()
            && other.day_of_month() == date.day_of_month()
    };
    if let Ok(now) = glib::DateTime::now_local() {
        if same_day(&now) {
            return gettext("Today");
        }
        if let Ok(yesterday) = glib::DateTime::from_unix_local(now.to_unix() - 86_400)
            && same_day(&yesterday)
        {
            return gettext("Yesterday");
        }
    }
    // Translators: strftime format for a day heading in the photo timeline, such as "3 June 2026".
    let format = gettext("%-d %B %Y");
    date.format(&format)
        .map(|s| s.to_string())
        .unwrap_or_else(|_| gettext("Unknown date"))
}

pub(crate) fn find_photo_index(model: &gio::ListStore, uid: &str) -> Option<u32> {
    for i in 0..model.n_items() {
        if let Some(obj) = model.item(i)
            && let Some(boxed) = obj.downcast_ref::<BoxedAnyObject>()
            && boxed.borrow::<PhotoItem>().uid == uid
        {
            return Some(i);
        }
    }
    None
}

pub(crate) fn format_capture_time(secs: i64) -> String {
    let date = glib::DateTime::from_unix_local(secs);
    // Translators: strftime format for a photo's capture date and time, such as "2026-06-03 14:05:09".
    let format = gettext("%Y-%m-%d %H:%M:%S");
    match date {
        Ok(d) => match d.format(&format) {
            Ok(s) => s.to_string(),
            Err(_) => gettext("Unknown Date"),
        },
        Err(_) => gettext("Unknown Date"),
    }
}

/// The capture time as a tile caption: the clock time alone, since the day is
/// already the section heading right above it.
pub(crate) fn short_capture_time(secs: i64) -> String {
    // Translators: strftime format for the time a photo was taken, shown on its tile, such as "14:05".
    let format = gettext("%H:%M");
    glib::DateTime::from_unix_local(secs)
        .and_then(|d| d.format(&format))
        .map(|s| s.to_string())
        .unwrap_or_default()
}

/// The capture date as a tile caption, for a timeline headed by month or year.
pub(crate) fn short_capture_date(secs: i64) -> String {
    // Translators: strftime format for the day a photo was taken, shown on its tile when the timeline is grouped by month or year, such as "3 Jun".
    let format = gettext("%-d %b");
    glib::DateTime::from_unix_local(secs)
        .and_then(|d| d.format(&format))
        .map(|s| s.to_string())
        .unwrap_or_default()
}

/// Fetch a timeline page from the daemon. When `append` is false the model is
/// cleared first (fresh load); otherwise the next page is tacked on.
/// The empty state for a timeline filtered to `kind`, favorites, the photos
/// in no album and/or a `month`: what is missing, in the filter's own words.
pub(crate) fn empty_timeline_text(
    kind: Option<PhotoKind>,
    favorites: bool,
    not_in_album: bool,
    month: Option<&str>,
) -> (String, String) {
    let args = [("month", month.unwrap_or_default())];
    let video = kind == Some(PhotoKind::Video);
    let raw = kind == Some(PhotoKind::Raw);
    if not_in_album && !favorites && kind.is_none() && month.is_none() {
        return (
            gettext("Every photo is in an album"),
            gettext("Turn off the album filter to see everything."),
        );
    }
    match (favorites, kind, month) {
        (false, None, None) => (
            gettext("No photos yet"),
            gettext("Photos you upload to Proton Drive appear here."),
        ),
        (true, None, None) => (
            gettext("No favorites yet"),
            gettext("Star a photo in the viewer or from its menu to find it here."),
        ),
        (true, _, _) => (
            match (video, raw, month.is_some()) {
                // Translators: {month} is a month and year, such as "June 2024".
                (true, _, true) => gettext_f("No favorite videos in {month}", &args),
                (true, _, false) => gettext("No favorite videos"),
                // Translators: {month} is a month and year, such as "June 2024".
                (_, true, true) => gettext_f("No favorite raw files in {month}", &args),
                (_, true, false) => gettext("No favorite raw files"),
                // Translators: {month} is a month and year, such as "June 2024".
                (_, _, true) => gettext_f("No favorite photos in {month}", &args),
                (_, _, false) => gettext("No favorite photos"),
            },
            gettext("Turn off the favorites filter to see everything."),
        ),
        (false, _, _) => (
            match (video, raw, month.is_some()) {
                // Translators: {month} is a month and year, such as "June 2024".
                (true, _, true) => gettext_f("No videos in {month}", &args),
                (true, _, false) => gettext("No videos"),
                // Translators: {month} is a month and year, such as "June 2024".
                (_, true, true) => gettext_f("No raw files in {month}", &args),
                (_, true, false) => gettext("No raw files"),
                // Translators: {month} is a month and year, such as "June 2024".
                (_, _, true) => gettext_f("No photos in {month}", &args),
                (_, _, false) => gettext("No photos"),
            },
            gettext("Try another filter or month."),
        ),
    }
}

/// Point the scrubber at `months` (newest first): one step per month, with a
/// mark and a year label where each year starts. Shown only for the whole,
/// unfiltered timeline with more than one month to move between.
fn fill_scrubber(ui: &Rc<Ui>, months: &[PhotoMonth]) {
    *ui.gallery.months.borrow_mut() = months.to_vec();
    let years = months
        .iter()
        .enumerate()
        .filter(|&(index, month)| index == 0 || months[index - 1].year != month.year)
        .map(|(index, month)| (index, month.year.to_string()))
        .collect();
    ui.gallery.scrubber.set_months(months.len(), years);
    sync_scrubber(ui);
}

/// Show the scrubber only where a month jump makes sense: the whole timeline,
/// not an album, a date window, the favorites or the unfiled photos.
pub(crate) fn sync_scrubber(ui: &Rc<Ui>) {
    let whole = !ui.gallery.in_collection()
        && ui.gallery.range.get().is_none()
        && !ui.gallery.favorites.get()
        && !ui.gallery.not_in_album.get();
    ui.gallery
        .scrubber
        .set_available(whole && ui.gallery.months.borrow().len() > 1);
}

/// How many photos the "On this day" strip asks for. Enough for a card per year
/// of a big library; the cards only need one cover each.
const MEMORIES_LIMIT: usize = 200;

/// Size of an "On this day" card's cover, in px.
const MEMORY_CARD_WIDTH: i32 = 144;
const MEMORY_CARD_HEIGHT: i32 = 92;

/// Ask the daemon for photos taken on today's date in earlier years, and fill
/// the "On this day" strip with a card per year. A failure leaves the strip
/// hidden: it is a nicety, not worth a toast.
fn refresh_memories(ui: &Rc<Ui>) {
    let rx = spawn_request(
        ui.dirs.control_socket(),
        Request::PhotosOnThisDay {
            limit: MEMORIES_LIMIT,
        },
    );
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let items = match rx.recv().await {
            Ok(Ok(Response::Photos { items, .. })) => items,
            _ => Vec::new(),
        };
        let this_year = glib::DateTime::now_local().map_or(0, |now| now.year());
        let cards = &ui.gallery.memory_cards;
        while let Some(child) = cards.first_child() {
            cards.remove(&child);
        }
        let years = memory_years(&items, this_year);
        ui.gallery.has_memories.set(!years.is_empty());
        for (years_ago, photos) in years {
            cards.append(&memory_card(&ui, years_ago, photos));
        }
        schedule_thumbs(&ui);
        sync_memories(&ui);
    });
}

/// Group "On this day" photos (newest first) by how many years ago they were
/// taken, nearest year first. Each group keeps the newest-first order, so its
/// first photo is the card's cover.
pub(crate) fn memory_years(items: &[PhotoItem], this_year: i32) -> Vec<(u32, Vec<PhotoItem>)> {
    let mut years: Vec<(u32, Vec<PhotoItem>)> = Vec::new();
    for item in items {
        let Ok(date) = glib::DateTime::from_unix_local(item.capture_time) else {
            continue;
        };
        let Ok(years_ago) = u32::try_from(this_year - date.year()) else {
            continue;
        };
        if years_ago == 0 {
            continue;
        }
        match years.iter_mut().find(|(y, _)| *y == years_ago) {
            Some((_, photos)) => photos.push(item.clone()),
            None => years.push((years_ago, vec![item.clone()])),
        }
    }
    years.sort_by_key(|(years_ago, _)| *years_ago);
    years
}

/// One "On this day" card: the year's newest photo as the cover, labelled with
/// how long ago it was. Clicking it scrolls the timeline to that day.
fn memory_card(ui: &Rc<Ui>, years_ago: u32, photos: Vec<PhotoItem>) -> gtk4::Button {
    let cover = photos[0].clone();
    let picture = gtk4::Picture::builder()
        .content_fit(gtk4::ContentFit::Cover)
        .can_shrink(true)
        .build();
    let placeholder = gtk4::Image::builder()
        .icon_name("pdfs-photos-symbolic")
        .pixel_size(24)
        .build();
    placeholder.add_css_class("photo-placeholder");
    let label = gtk4::Label::builder()
        .label(ngettext_f(
            "{n} year ago",
            "{n} years ago",
            u64::from(years_ago),
            &[],
        ))
        .halign(gtk4::Align::Fill)
        .valign(gtk4::Align::End)
        .xalign(0.0)
        .build();
    label.add_css_class("memory-label");

    // Sized here rather than on the picture: an overlay takes its size from
    // its main child, which is the placeholder glyph.
    let overlay = gtk4::Overlay::new();
    overlay.set_size_request(MEMORY_CARD_WIDTH, MEMORY_CARD_HEIGHT);
    overlay.set_child(Some(&placeholder));
    overlay.add_overlay(&picture);
    overlay.add_overlay(&label);
    overlay.set_overflow(gtk4::Overflow::Hidden);
    overlay.add_css_class("memory-cover");

    let day = section_heading(cover.capture_time, Grouping::Day);
    let card = gtk4::Button::builder()
        .child(&overlay)
        .tooltip_text(ngettext_f(
            "{date}, {n} photo",
            "{date}, {n} photos",
            photos.len() as u64,
            &[("date", &day)],
        ))
        .build();
    card.add_css_class("flat");
    card.add_css_class("memory-card");

    want_thumb(ui, &cover, &picture);
    let ui_click = ui.clone();
    card.connect_clicked(move |_| {
        // The timeline is newest first, so the day's newest photo is the first
        // one older than a second past it.
        ui_click.gallery.jump.set(Some(cover.capture_time + 1));
        continue_jump(&ui_click);
    });
    card
}

/// Whether the "On this day" strip belongs in the timeline: only atop the
/// whole, unfiltered timeline, and only when it has cards.
fn shows_memories(ui: &Rc<Ui>) -> bool {
    let whole = !ui.gallery.in_collection()
        && ui.gallery.kind.get().is_none()
        && ui.gallery.range.get().is_none()
        && !ui.gallery.favorites.get()
        && !ui.gallery.not_in_album.get();
    whole && ui.gallery.has_memories.get() && ui.gallery.model.n_items() > 0
}

/// Add or drop the "On this day" row at the head of the timeline. Only that
/// one row changes, so the rest of the list keeps its widgets and position.
fn sync_memories(ui: &Rc<Ui>) {
    let store = &ui.gallery.groups;
    let shown = memory_prefix(store) == 1;
    match (shown, shows_memories(ui)) {
        (false, true) => store.insert(0, &BoxedAnyObject::new(GalleryRow::Memories)),
        (true, false) => store.remove(0),
        _ => {}
    }
}

/// "March 2024" for the scrubber's month `index`.
fn scrubber_label(months: &[PhotoMonth], index: usize) -> String {
    months
        .get(index)
        .map_or_else(String::new, |m| month_label(m.year, m.month))
}

/// Move the knob to the month at the top of the timeline. The scrubber itself
/// ignores this while the user has it in hand.
fn sync_scrubber_position(ui: &Rc<Ui>) {
    if !ui.gallery.scrubber.is_available() {
        return;
    }
    let Some((uid, _)) = top_anchor(ui) else {
        return;
    };
    let Some((_, capture_time)) = ui.gallery.row_by_photo.borrow().get(&uid).copied() else {
        return;
    };
    let months = ui.gallery.months.borrow();
    if let Some(index) = month_index(&months, capture_time) {
        ui.gallery.scrubber.set_value(index);
    }
}

/// Which of `months` (newest first) `capture_time` falls in; the nearest one
/// when it falls between them.
pub(crate) fn month_index(months: &[PhotoMonth], capture_time: i64) -> Option<usize> {
    let position = months
        .iter()
        .position(|m| month_range(m.year, m.month).is_some_and(|(from, _)| capture_time >= from));
    match position {
        Some(index) => Some(index),
        None => months.len().checked_sub(1),
    }
}

/// Wire the scrubber: the month names in its bubble, and the jump once it
/// rests on a month.
fn wire_scrubber(ui: &Rc<Ui>) {
    let ui_label = ui.clone();
    ui.gallery
        .scrubber
        .set_label_func(move |index| scrubber_label(&ui_label.gallery.months.borrow(), index));
    let ui_pick = ui.clone();
    ui.gallery.scrubber.connect_pick(move |index| {
        if let Some(source) = ui_pick.gallery.scrub_source.borrow_mut().take() {
            source.remove();
        }
        let ui_jump = ui_pick.clone();
        let source = glib::timeout_add_local_once(SCRUB_DEBOUNCE, move || {
            ui_jump.gallery.scrub_source.borrow_mut().take();
            jump_to_month(&ui_jump, index);
        });
        *ui_pick.gallery.scrub_source.borrow_mut() = Some(source);
    });
}

/// Scroll the timeline to the scrubber's month `index`, loading pages until
/// its first photo is in.
fn jump_to_month(ui: &Rc<Ui>, index: usize) {
    let end = {
        let months = ui.gallery.months.borrow();
        months
            .get(index)
            .and_then(|m| month_range(m.year, m.month))
            .map(|(_, to)| to)
    };
    ui.gallery.jump.set(end);
    continue_jump(ui);
}

/// One step of a scrubber jump: scroll there when the month is loaded, or load
/// a long page and come back when it lands.
fn continue_jump(ui: &Rc<Ui>) {
    let Some(end) = ui.gallery.jump.get() else {
        return;
    };
    let model = &ui.gallery.model;
    // Newest first, so the month's first photo is the first one older than
    // its end.
    let landing = (0..model.n_items()).find(|idx| {
        model
            .item(*idx)
            .and_downcast::<BoxedAnyObject>()
            .is_some_and(|boxed| boxed.borrow::<PhotoItem>().capture_time < end)
    });
    if landing.is_none() && ui.gallery.has_more.get() {
        let ui_page = ui.clone();
        ui.gallery
            .page_waiters
            .borrow_mut()
            .push(Box::new(move || continue_jump(&ui_page)));
        ui.gallery.burst.set(true);
        load_gallery(ui, true);
        return;
    }
    ui.gallery.jump.set(None);
    let target = landing.or_else(|| model.n_items().checked_sub(1));
    let Some(uid) = target
        .and_then(|idx| model.item(idx))
        .and_downcast::<BoxedAnyObject>()
        .map(|boxed| boxed.borrow::<PhotoItem>().uid.clone())
    else {
        return;
    };
    let Some(row) = row_of_photo(&ui.gallery, &uid) else {
        return;
    };
    // Land on the day heading above the photo when it opens a day.
    let heading = row
        .checked_sub(1)
        .filter(|above| {
            ui.gallery
                .groups
                .item(*above)
                .and_downcast::<BoxedAnyObject>()
                .is_some_and(|boxed| {
                    matches!(*boxed.borrow::<GalleryRow>(), GalleryRow::Heading(_))
                })
        })
        .unwrap_or(row);
    ui.gallery
        .list
        .scroll_to(heading, gtk4::ListScrollFlags::empty(), None);
}

/// Load the next page when the timeline does not fill the window yet: with no
/// scrollbar there is no scrolling to trigger it.
fn fill_viewport(ui: &Rc<Ui>) {
    if !ui.gallery.has_more.get() || ui.gallery.loading.get() {
        return;
    }
    let ui = ui.clone();
    glib::idle_add_local_once(move || {
        let Some(adj) = ui.gallery.list.vadjustment() else {
            return;
        };
        let timeline = ui.gallery.content.visible_child_name().as_deref() == Some("timeline");
        if timeline
            && ui.gallery.has_more.get()
            && adj.page_size() > 0.0
            && viewport_unfilled(adj.upper(), adj.page_size())
        {
            load_gallery(&ui, true);
        }
    });
}

/// Whether content `upper` px tall leaves a viewport `page_size` px tall short
/// of a screen and a half to scroll through, the margin the scrolling pager
/// keeps. Below it the pager would never fire.
pub(crate) fn viewport_unfilled(upper: f64, page_size: f64) -> bool {
    upper <= page_size * 2.5 + 1.0
}

/// Select every photo loaded so far (Ctrl+A).
pub(crate) fn select_all_photos(ui: &Rc<Ui>) {
    set_selection_mode(ui, true);
    {
        let mut selected = ui.gallery.selected.borrow_mut();
        for idx in 0..ui.gallery.model.n_items() {
            if let Some(boxed) = ui.gallery.model.item(idx).and_downcast::<BoxedAnyObject>() {
                selected.insert(boxed.borrow::<PhotoItem>().uid.clone());
            }
        }
    }
    sync_selection_bar(ui);
    repaint_gallery(ui);
}

/// A tile's right-click menu.
fn show_photo_menu(ui: &Rc<Ui>, photo: &PhotoItem, anchor: &gtk4::Button, x: f64, y: f64) {
    let mut menu = ActionMenu::new();
    let (ui_c, uid) = (ui.clone(), photo.uid.clone());
    let label = if photo.kind == PhotoKind::Video {
        pgettext("verb", "Play")
    } else {
        pgettext("verb", "Open")
    };
    menu.item(&label, move || {
        open_photo_viewer(&ui_c, uid.clone());
    });
    let (ui_c, uid) = (ui.clone(), photo.uid.clone());
    // Translators: a check item in a photo's menu, on while the photo is a favorite.
    let favorite_label = pgettext("state", "Favorite");
    menu.toggle(&favorite_label, photo.favorite, move |favorite| {
        set_photo_favorite(&ui_c, uid.clone(), favorite)
    });
    let (ui_c, uid) = (ui.clone(), photo.uid.clone());
    menu.item(&pgettext("verb", "Select"), move || {
        set_selection_mode(&ui_c, true);
        toggle_selected(&ui_c, &uid);
    });
    menu.section();
    let (ui_c, uid) = (ui.clone(), photo.uid.clone());
    menu.item(&gettext("Add to Album…"), move || {
        prompt_add_to_album(&ui_c, vec![uid.clone()], None)
    });
    if photo_shareable(ui) {
        let (ui_c, uid, name) = (
            ui.clone(),
            photo.uid.clone(),
            photo.name.clone().unwrap_or_default(),
        );
        menu.item(&gettext("Share…"), move || {
            share_photo(&ui_c, uid.clone(), name.clone(), None)
        });
    }
    let open_album = ui.gallery.album.borrow().clone();
    if let Some(album) = open_album.filter(|album| !album.shared) {
        let (ui_c, uid) = (ui.clone(), photo.uid.clone());
        menu.item(&gettext("Remove from Album"), move || {
            remove_from_album(&ui_c, &album, vec![uid.clone()])
        });
    }
    menu.section();
    let (ui_c, uid) = (ui.clone(), photo.uid.clone());
    menu.item(&gettext("Move to Trash…"), move || {
        confirm_trash_photos(&ui_c, vec![uid.clone()])
    });
    menu.popup_at(anchor, x, y);
}

/// Star or unstar a photo from the grid, and show the new state.
fn set_photo_favorite(ui: &Rc<Ui>, uid: String, favorite: bool) {
    let rx = spawn_request(
        ui.dirs.control_socket(),
        Request::SetPhotoFavorite {
            uid: uid.clone(),
            favorite,
        },
    );
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        match rx.recv().await {
            Ok(Ok(Response::Ok { .. })) => {
                set_gallery_favorite(&ui, &uid, favorite);
                repaint_gallery(&ui);
                toast(
                    &ui,
                    &if favorite {
                        gettext("Added to Favorites")
                    } else {
                        gettext("Removed from Favorites")
                    },
                );
            }
            Ok(Ok(Response::Error { message, .. })) => {
                toast_error(&ui, &gettext("Couldn't change the favorite"), &message)
            }
            _ => toast_error(
                &ui,
                &gettext("Couldn't change the favorite"),
                &gettext("The Proton Drive service didn't respond."),
            ),
        }
    });
}

/// Whether the photos on show are the user's own to share: everything but an
/// album someone else shared, whose photos live on that person's volume.
pub(crate) fn photo_shareable(ui: &Ui) -> bool {
    !ui.gallery
        .album
        .borrow()
        .as_ref()
        .is_some_and(|album| album.shared)
}

/// Open the Share dialog for one photo, addressed by uid: the photos volume
/// has no path in any mount. Over `parent` when the lightbox is open.
pub(crate) fn share_photo(ui: &Rc<Ui>, uid: String, name: String, parent: Option<gtk4::Window>) {
    let entry = DirEntry {
        uid,
        name,
        ..DirEntry::default()
    };
    open_share_dialog_over(ui, &entry, parent);
}

/// Whether the photo grid is the view the Photos page shows: an album or a
/// place, or the timeline itself. Under Albums or Places it is out of sight.
pub(crate) fn photo_grid_shown(ui: &Ui) -> bool {
    ui.gallery.in_collection() || ui.gallery.view_switch.active() == VIEW_TIMELINE
}

pub(crate) fn load_gallery(ui: &Rc<Ui>, append: bool) {
    load_gallery_page(ui, append, None);
}

pub(crate) fn refresh_visible_photos(ui: &Rc<Ui>) {
    if ui.gallery.loading.get() {
        ui.gallery.changes_pending.set(true);
        return;
    }
    if !photo_grid_shown(ui) {
        ui.gallery.timeline_stale.set(true);
        return;
    }
    let scroll = ui
        .gallery
        .list
        .vadjustment()
        .map_or(0.0, |adjustment| adjustment.value());
    load_gallery_page(ui, false, Some(scroll));
}

fn load_gallery_page(ui: &Rc<Ui>, append: bool, keep_scroll: Option<f64>) {
    sync_filter_badge(ui);
    // A load would put the grid, or its status page, on screen in place of
    // the Albums or Places view the user is looking at. Leave the timeline to
    // be read again when they switch back to it.
    if !photo_grid_shown(ui) {
        ui.gallery.timeline_stale.set(true);
        // A scrubber jump was paging the grid the user has just left.
        ui.gallery.jump.set(None);
        return;
    }
    if ui.gallery.loading.get() {
        // A filter flipped while a page is on its way: that page answers the
        // old question, so fetch again once it lands. More pages can wait.
        if !append {
            ui.gallery.reload_pending.set(true);
        }
        return;
    }
    // An open album or place pages itself instead of the timeline; everything
    // downstream — the model, the sections, the thumbnails, the lightbox — is
    // the same.
    let album = ui.gallery.album.borrow().as_ref().map(|a| a.uid.clone());
    let place = ui.gallery.place.borrow().clone();
    let collection = album.is_some() || place.is_some();
    if !append && keep_scroll.is_none() {
        // A scrubber jump looks for a month of the listing being replaced:
        // another filter, album or place has its own months, if any.
        ui.gallery.jump.set(None);
        // Fresh load: clear the timeline and show Loading until the first page lands.
        ui.gallery.model.remove_all();
        ui.gallery.new_listing();
        gallery_status(
            ui,
            "pdfs-photos-symbolic",
            &gettext("Loading photos…"),
            &gettext("Reading your Proton Drive timeline."),
            false,
        );
        // Rebuild the date jump for the current kind, but only for a full-span
        // load — a jump *to* a month sets a range and reloads, and refreshing the
        // dropdown then would fight the selection the user just made. An album
        // has no date jump at all.
        if !collection && ui.gallery.range.get().is_none() {
            refresh_photo_months(ui);
        }
        sync_scrubber(ui);
        if !collection {
            refresh_memories(ui);
        }
        sync_memories(ui);
    }
    if keep_scroll.is_some() && !collection && ui.gallery.range.get().is_none() {
        refresh_photo_months(ui);
    }
    let offset = if append {
        ui.gallery.model.n_items() as usize
    } else {
        0
    };
    let limit = if keep_scroll.is_some() {
        (ui.gallery.model.n_items() as usize).clamp(PHOTOS_PAGE, JUMP_PAGE)
    } else if ui.gallery.burst.replace(false) {
        JUMP_PAGE
    } else {
        PHOTOS_PAGE
    };
    ui.gallery.loading.set(true);
    ui.gallery.pager.set_visible(append);

    ui.busy_begin();
    let request = {
        let place = place.clone();
        let kind = ui.gallery.kind.get();
        let range = ui.gallery.range.get();
        let favorites = ui.gallery.favorites.get();
        let not_in_album = ui.gallery.not_in_album.get();
        move |offset, limit| match (&album, &place) {
            (Some(uid), _) => Request::AlbumPhotos {
                uid: uid.clone(),
                offset,
                limit,
            },
            (None, Some(scope)) => Request::PhotosByUid {
                uids: scope.page(offset, limit),
            },
            (None, None) => Request::PhotosTimeline {
                offset,
                limit,
                kind,
                range,
                favorites,
                not_in_album,
            },
        }
    };
    // Whether there may be more after a page.
    let has_more = move |offset: usize, limit: usize, items: &[PhotoItem]| match &place {
        Some(scope) => scope.settle(offset, limit, items),
        None => items.len() == limit,
    };
    let held = ui.gallery.model.n_items() as usize;
    let rx = spawn_request(ui.dirs.control_socket(), request(offset, limit));
    let ui = ui.clone();
    glib::spawn_future_local(async move {
        let mut result = rx.recv().await;
        let mut more = match &result {
            Ok(Ok(Response::Photos { items, .. })) => has_more(offset, limit, items),
            _ => false,
        };
        // One reply holds no more than a long page. A refresh reads on until it
        // has as many as the grid, which would otherwise end above the photos
        // on screen.
        while keep_scroll.is_some()
            && more
            && let Ok(Ok(Response::Photos { items, .. })) = &mut result
            && items.len() < held
        {
            let offset = items.len();
            let limit = (held - offset).clamp(PHOTOS_PAGE, JUMP_PAGE);
            let page = spawn_request(ui.dirs.control_socket(), request(offset, limit));
            match page.recv().await {
                Ok(Ok(Response::Photos { items: next, .. })) => {
                    more = has_more(offset, limit, &next) && !next.is_empty();
                    items.extend(next);
                }
                failed => result = failed,
            }
        }
        ui.busy_end();
        ui.gallery.loading.set(false);
        ui.gallery.pager.set_visible(false);
        if ui.gallery.reload_pending.take() {
            load_gallery(&ui, false);
            return;
        }
        if ui.gallery.changes_pending.replace(false) {
            refresh_visible_photos(&ui);
            return;
        }
        // Whoever waited on this page runs once the reply below has put it in
        // the model, whichever way that goes.
        let waiters = std::mem::take(&mut *ui.gallery.page_waiters.borrow_mut());
        if !waiters.is_empty() {
            glib::idle_add_local_once(move || waiters.into_iter().for_each(|waiter| waiter()));
        }
        // The user left for Albums or Places while the page was on its way;
        // painting it now would switch the view under them.
        if !photo_grid_shown(&ui) {
            ui.gallery.timeline_stale.set(true);
            return;
        }
        match result {
            Ok(Ok(Response::Photos {
                available,
                items,
                counts,
            })) => {
                // Nothing can go into a library the account does not have; the
                // SDK refuses the upload before sending it (issue #38).
                ui.gallery.library.set(available);
                ui.gallery
                    .upload
                    .set_sensitive(available && *ui.mounted.borrow());
                if !available {
                    gallery_status(
                        &ui,
                        "image-missing-symbolic",
                        &gettext("No photo library"),
                        &gettext("This Proton account doesn't have Photos enabled."),
                        false,
                    );
                    return;
                }
                ui.gallery.has_more.set(more);
                // Label the filter tabs with live per-kind counts.
                if let Some(counts) = counts {
                    update_gallery_tabs(&ui, counts);
                }
                // Take the daemon's word on which photos can never have a
                // thumbnail, so their tiles show a placeholder from the first
                // frame instead of queueing a request that can only fail.
                {
                    let mut nothumb = ui.gallery.photo_nothumb.borrow_mut();
                    for item in items.iter().filter(|item| item.no_thumb) {
                        nothumb.insert(item.uid.clone());
                    }
                }
                let items: Vec<_> = items.into_iter().map(BoxedAnyObject::new).collect();
                let old = if append {
                    0
                } else {
                    ui.gallery.model.n_items()
                };
                ui.gallery.model.splice(offset as u32, old, &items);
                if !append {
                    ui.gallery.new_listing();
                }
                repaint_rows(&ui, append.then_some(offset as u32));
                if let (Some(scroll), Some(adjustment)) =
                    (keep_scroll, ui.gallery.list.vadjustment())
                {
                    glib::idle_add_local_once(move || adjustment.set_value(scroll));
                }
                // The rows are swapped in place, which keeps the old scroll
                // offset; a fresh load (another kind, month, album or place)
                // reads from its newest photo.
                if !append
                    && keep_scroll.is_none()
                    && ui
                        .gallery
                        .list
                        .model()
                        .is_some_and(|rows| rows.n_items() > 0)
                {
                    ui.gallery
                        .list
                        .scroll_to(0, gtk4::ListScrollFlags::NONE, None);
                }
                if ui.gallery.model.n_items() == 0 {
                    let filtered = ui.gallery.kind.get().is_some()
                        || ui.gallery.favorites.get()
                        || ui.gallery.not_in_album.get()
                        || ui.gallery.range.get().is_some();
                    let (title, description) = if ui.gallery.album.borrow().is_some() {
                        (
                            gettext("Empty album"),
                            gettext("This album has no photos in it."),
                        )
                    } else {
                        let month = ui
                            .gallery
                            .range
                            .get()
                            .and_then(|_| ui.gallery.dates.selected_item())
                            .and_downcast::<gtk4::StringObject>()
                            .map(|month| month.string().to_string());
                        empty_timeline_text(
                            ui.gallery.kind.get(),
                            ui.gallery.favorites.get(),
                            ui.gallery.not_in_album.get(),
                            month.as_deref(),
                        )
                    };
                    gallery_status(
                        &ui,
                        if ui.gallery.favorites.get() {
                            "starred-symbolic"
                        } else {
                            "pdfs-photos-symbolic"
                        },
                        &title,
                        &description,
                        false,
                    );
                    // Only the whole, unfiltered timeline offers Upload: an
                    // empty *album* is filled by adding existing photos to it,
                    // and an empty filter is not a library that needs photos.
                    ui.gallery
                        .empty_actions
                        .set_visible(!ui.gallery.in_collection() && !filtered);
                    return;
                }
                ui.gallery.content.set_visible_child_name("timeline");
                fill_viewport(&ui);
            }
            _ if keep_scroll.is_some() && ui.gallery.model.n_items() > 0 => {}
            // A failed *next* page keeps the photos already on screen — the failure
            // goes to a toast rather than wiping the timeline for a status page.
            Ok(Ok(Response::Error { message, .. })) if append => {
                toast_error(&ui, &gettext("Couldn't load more photos"), &message)
            }
            Ok(Ok(Response::Error { message, .. })) => gallery_status(
                &ui,
                "dialog-warning-symbolic",
                &gettext("Couldn't load photos"),
                &message,
                false,
            ),
            Ok(Ok(_)) => gallery_status(
                &ui,
                "dialog-warning-symbolic",
                &gettext("Couldn't load photos"),
                &gettext("Unexpected reply from the Proton Drive service."),
                false,
            ),
            Ok(Err(_)) | Err(_) if append => toast_error(
                &ui,
                &gettext("Couldn't load more photos"),
                &gettext("The Proton Drive service didn't respond."),
            ),
            Ok(Err(_)) | Err(_) => gallery_unreachable(&ui),
        }
    });
}

/// Swap the Photos content area to the status page, hiding the pager. Retry is
/// offered only when restarting the mount service could actually fix it.
pub(crate) fn gallery_status(ui: &Rc<Ui>, icon: &str, title: &str, description: &str, retry: bool) {
    ui.gallery.status.set_icon_name(Some(icon));
    ui.gallery.status.set_title(title);
    ui.gallery
        .status
        .set_description(Some(&gtk4::glib::markup_escape_text(description)));
    ui.gallery.retry.set_visible(retry);
    // Only the empty timeline offers a way to fill it; every other status turns
    // those buttons back off.
    ui.gallery.empty_actions.set_visible(false);
    ui.gallery.has_more.set(false);
    ui.gallery.content.set_visible_child_name("status");
}

/// Photos counterpart of [`browser_unreachable`]: auto-retry while the mount is
/// still starting, surface an actionable error + Retry once it's actually down.
pub(crate) fn gallery_unreachable(ui: &Rc<Ui>) {
    service_unreachable(ui, "gallery", gallery_status, |ui| load_gallery(ui, false));
}

#[cfg(test)]
mod tests {
    use super::{
        GalleryRow, Grouping, PHOTOS_PAGE, ROW_DEFAULT, ROW_MAX, ROW_MIN, ROW_STEP, SectionHeading,
        TEXTURE_CACHE_BYTES, TILE_GAP, TILE_RATIO_MAX, TILE_RATIO_MIN, Tile, active_filters,
        copy_over, copy_without_overwrite, empty_timeline_text, grouping_for, memory_years,
        month_index, month_range, plan_grid, plan_justified, section_heading, texture_bytes,
        tile_ratio, viewport_unfilled,
    };
    use pdfs_core::control::{PhotoItem, PhotoKind, PhotoMonth};

    /// A row replaced in the list costs the timeline its place, so a selection
    /// must be one that the row on screen can show (B491).
    #[test]
    fn a_selection_changes_what_a_row_shows_but_not_its_layout() {
        let tile = |uid: &str, selected: bool, width: i32| Tile {
            photo: PhotoItem {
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
            },
            width,
            height: 100,
            selecting: selected,
            selected,
            grouping: Grouping::Day,
        };
        let row = |tiles: Vec<Tile>| GalleryRow::Tiles {
            section: "Today".into(),
            tiles,
            last: false,
        };
        let shown = row(vec![tile("a", false, 90), tile("b", false, 90)]);
        let picked = row(vec![tile("a", true, 90), tile("b", false, 90)]);
        assert!(!picked.same_as(&shown));
        assert!(picked.same_layout(&shown));
        for other in [
            row(vec![tile("a", false, 90), tile("c", false, 90)]),
            row(vec![tile("a", false, 90), tile("b", false, 80)]),
            row(vec![tile("a", false, 90)]),
        ] {
            assert!(!other.same_layout(&shown));
        }

        let heading = |uids: &[&str], selected| {
            GalleryRow::Heading(SectionHeading {
                label: "Today".into(),
                uids: uids.iter().map(|uid| uid.to_string()).collect(),
                selecting: selected,
                selected,
            })
        };
        assert!(heading(&["a"], true).same_layout(&heading(&["a"], false)));
        assert!(!heading(&["a", "b"], false).same_layout(&heading(&["a"], false)));
    }

    #[test]
    fn the_texture_cache_is_budgeted_by_decoded_pixels() {
        assert_eq!(texture_bytes(512, 384), 512 * 384 * 4);
        // A broken size still costs something, so it can't pile up for free.
        assert_eq!(texture_bytes(0, 512), 1);
        assert_eq!(texture_bytes(-1, -1), 1);
        // Ordinary thumbnails: well over two dense screens' worth fit.
        assert!(TEXTURE_CACHE_BYTES / texture_bytes(512, 384) >= 600);
    }

    #[test]
    fn the_scrubber_finds_the_month_a_photo_was_taken_in() {
        let months = [(2026, 3), (2025, 12), (2025, 11)].map(|(year, month)| PhotoMonth {
            year,
            month,
            count: 1,
        });
        let mid = |year, month| month_range(year, month).unwrap().0 + 86_400 * 10;
        assert_eq!(month_index(&months, mid(2026, 3)), Some(0));
        assert_eq!(month_index(&months, mid(2025, 12)), Some(1));
        // A month with no photos of its own lands on the next older one.
        assert_eq!(month_index(&months, mid(2026, 1)), Some(1));
        assert_eq!(month_index(&months, mid(2020, 1)), Some(2));
    }

    #[test]
    fn square_tiles_span_the_content_width() {
        for width in [0, 40, 640, 900, 1440, 1920, 2560] {
            for target in [ROW_MIN, ROW_DEFAULT, ROW_MAX] {
                let (columns, size) = plan_grid(width, target);
                let columns = columns as i32;
                let row = columns * size + TILE_GAP * (columns - 1);
                assert!(size > 0 && columns > 0);
                assert!(
                    width < target || row <= width,
                    "{row}px overflows {width}px"
                );
                assert!(
                    width < target || width - row < columns,
                    "{row}px leaves a margin in {width}px"
                );
            }
        }
    }

    /// Every row but the last spans the width to the pixel, gaps included,
    /// and no row is wider than the width.
    #[test]
    fn justified_rows_span_the_content_width() {
        let ratios: Vec<f64> = (0..60)
            .map(|i| [1.5, 0.75, 1.0, 1.78, 0.5625, 2.5, 1.33][i % 7])
            .collect();
        for width in [360, 640, 901, 1440, 2560] {
            for target in [ROW_MIN, ROW_DEFAULT, ROW_MAX] {
                let rows = plan_justified(&ratios, width, target);
                assert_eq!(rows.iter().map(Vec::len).sum::<usize>(), ratios.len());
                for (index, row) in rows.iter().enumerate() {
                    let span: i32 =
                        row.iter().map(|(w, _)| w).sum::<i32>() + TILE_GAP * (row.len() as i32 - 1);
                    assert!(span <= width, "{span}px overflows {width}px");
                    if index + 1 < rows.len() {
                        assert_eq!(span, width, "row {index} at {width}px, {target}px");
                    }
                    let height = row[0].1;
                    assert!(row.iter().all(|(_, h)| *h == height), "one height per row");
                }
            }
        }
    }

    /// A row lands near the zoom level: never more than half a tile's height
    /// off, whichever way it rounds.
    #[test]
    fn justified_rows_stay_near_the_zoom_level() {
        let ratios = vec![1.33; 40];
        for target in [ROW_MIN, ROW_DEFAULT, ROW_MAX] {
            let rows = plan_justified(&ratios, 1440, target);
            for row in &rows[..rows.len() - 1] {
                let height = row[0].1;
                assert!(
                    (height - target).abs() <= target / 2,
                    "{height}px row for a {target}px zoom"
                );
            }
        }
    }

    /// Two photos from one day stay at the zoom level rather than being
    /// stretched to fill a wide window.
    #[test]
    fn the_last_row_is_not_stretched() {
        let rows = plan_justified(&[1.5, 0.75], 1920, ROW_DEFAULT);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0], vec![(270, ROW_DEFAULT), (135, ROW_DEFAULT)]);
    }

    #[test]
    fn a_tile_takes_the_shape_of_its_photo_within_bounds() {
        assert_eq!(tile_ratio(None), 1.0);
        assert_eq!(tile_ratio(Some(f64::NAN)), 1.0);
        assert_eq!(tile_ratio(Some(0.0)), 1.0);
        assert_eq!(tile_ratio(Some(1.5)), 1.5);
        assert_eq!(tile_ratio(Some(0.1)), TILE_RATIO_MIN);
        assert_eq!(tile_ratio(Some(9.0)), TILE_RATIO_MAX);
        // A portrait photo is narrower than a landscape one in the same row.
        let rows = plan_justified(&[1.5, 0.75, 1.5, 0.75, 1.5], 900, ROW_DEFAULT);
        assert!(rows[0][0].0 > rows[0][1].0);
    }

    /// Saving copies never replaces a file: a taken name gets a number.
    #[test]
    fn a_saved_copy_takes_a_free_name() {
        let dir = std::env::temp_dir().join(format!("pdfs-copy-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("source");
        std::fs::write(&source, b"new").unwrap();
        std::fs::write(dir.join("photo.jpg"), b"old").unwrap();
        let source = source.to_str().unwrap();
        copy_without_overwrite(source, &dir, "photo.jpg").unwrap();
        copy_without_overwrite(source, &dir, "photo.jpg").unwrap();
        copy_without_overwrite(source, &dir, "../escape").unwrap();
        assert_eq!(std::fs::read(dir.join("photo.jpg")).unwrap(), b"old");
        assert_eq!(std::fs::read(dir.join("photo (2).jpg")).unwrap(), b"new");
        assert_eq!(std::fs::read(dir.join("photo (3).jpg")).unwrap(), b"new");
        assert_eq!(std::fs::read(dir.join("escape")).unwrap(), b"new");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A copy that fails, on a full disk say, leaves nothing that looks like the
    /// photo (B467).
    #[test]
    fn a_failed_copy_leaves_no_file() {
        let dir = std::env::temp_dir().join(format!("pdfs-copy-failed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("folder")).unwrap();
        // Opening a folder works, and reading it fails.
        let source = dir.join("folder");
        copy_without_overwrite(source.to_str().unwrap(), &dir, "photo.jpg").unwrap_err();
        assert!(!dir.join("photo.jpg").exists());
        copy_over(&source, &dir.join("chosen.jpg")).unwrap_err();
        assert!(!dir.join("chosen.jpg").exists());
        // Nothing was written yet, so what was there stays.
        std::fs::write(dir.join("chosen.jpg"), b"old").unwrap();
        copy_over(&dir.join("gone"), &dir.join("chosen.jpg")).unwrap_err();
        assert_eq!(std::fs::read(dir.join("chosen.jpg")).unwrap(), b"old");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A first page zoomed all the way out fits on one screen, with nothing
    /// to scroll: the next page has to load without a scroll asking for it.
    #[test]
    fn a_page_zoomed_out_onto_one_screen_asks_for_more() {
        let (columns, size) = plan_grid(1580, ROW_MIN);
        let rows = PHOTOS_PAGE.div_ceil(columns) as i32;
        let height = f64::from(rows * (size + TILE_GAP) + 40);
        assert!(viewport_unfilled(height, 880.0));
        assert!(viewport_unfilled(880.0, 880.0));
        assert!(!viewport_unfilled(880.0 * 3.0, 880.0));
    }

    #[test]
    fn zooming_in_puts_fewer_tiles_in_a_row() {
        assert!(plan_grid(1920, ROW_MIN).0 > plan_grid(1920, ROW_DEFAULT).0);
        assert!(plan_grid(1920, ROW_DEFAULT).0 > plan_grid(1920, ROW_MAX).0);
        let (_, size) = plan_grid(1920, ROW_DEFAULT);
        assert!((size - ROW_DEFAULT).abs() < ROW_DEFAULT / 2);
    }

    #[test]
    fn only_big_tiles_are_headed_by_day() {
        assert_eq!(grouping_for(ROW_MAX), Grouping::Day);
        assert_eq!(grouping_for(ROW_DEFAULT + 2 * ROW_STEP), Grouping::Day);
        assert_eq!(grouping_for(ROW_DEFAULT), Grouping::Month);
        assert_eq!(grouping_for(ROW_DEFAULT - 3 * ROW_STEP), Grouping::Month);
        assert_eq!(grouping_for(ROW_MIN), Grouping::Year);
    }

    #[test]
    fn month_and_year_sections_are_headed_by_the_month_and_the_year() {
        let Some((from, _)) = month_range(2024, 6) else {
            panic!("June 2024 is a month");
        };
        let noon = from + 14 * 86_400 + 12 * 3_600;
        assert_eq!(section_heading(noon, Grouping::Year), "2024");
        assert_eq!(
            section_heading(noon, Grouping::Month),
            section_heading(from, Grouping::Month),
            "every day of a month shares its heading"
        );
        assert_ne!(
            section_heading(noon, Grouping::Day),
            section_heading(from, Grouping::Day)
        );
    }

    #[test]
    fn the_filter_badge_counts_each_active_filter_once() {
        assert_eq!(active_filters(None, false, false, None), 0);
        assert_eq!(active_filters(Some(PhotoKind::Raw), false, false, None), 1);
        assert_eq!(
            active_filters(Some(PhotoKind::Video), true, true, Some((0, 1))),
            4
        );
    }

    /// The strip shows the nearest year first, with each year's newest photo
    /// as its cover, and never this year's own photos.
    #[test]
    fn on_this_day_cards_go_nearest_year_first() {
        let photo = |uid: &str, year: i32, hour: i32| {
            let Some((from, _)) = month_range(year, 6) else {
                panic!("June {year} is a month");
            };
            PhotoItem {
                uid: uid.into(),
                capture_time: from + 14 * 86_400 + i64::from(hour) * 3_600,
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
        };
        // Newest first, the way the daemon sends them.
        let items = [
            photo("today", 2026, 9),
            photo("late", 2025, 18),
            photo("early", 2025, 8),
            photo("old", 2021, 12),
        ];
        let years = memory_years(&items, 2026);
        let summary: Vec<(u32, Vec<&str>)> = years
            .iter()
            .map(|(ago, photos)| (*ago, photos.iter().map(|p| p.uid.as_str()).collect()))
            .collect();
        assert_eq!(summary, [(1, vec!["late", "early"]), (5, vec!["old"])]);
    }

    #[test]
    fn an_empty_filter_names_what_it_filtered() {
        assert_eq!(
            empty_timeline_text(None, false, false, None).0,
            "No photos yet"
        );
        assert_eq!(
            empty_timeline_text(None, true, false, None).0,
            "No favorites yet"
        );
        assert_eq!(
            empty_timeline_text(Some(PhotoKind::Video), false, false, Some("June 2024")).0,
            "No videos in June 2024"
        );
        assert_eq!(
            empty_timeline_text(Some(PhotoKind::Raw), true, false, None).0,
            "No favorite raw files"
        );
        assert_eq!(
            empty_timeline_text(None, false, true, None).0,
            "Every photo is in an album"
        );
    }
}

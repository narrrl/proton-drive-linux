//! The tiles under the markers: which are on screen, which are still to come,
//! and the names set over them.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use gtk4::{cairo, gdk, glib, graphene, gsk, pango};
use proton_gallery_rs::places::{Ring, World, borders, land};

use super::camera::{Size, View};
use super::tiles::{self, Done, Label, LabelClass, Palette, TILE_EDGE, TileKey, Tiles};

/// How many map tiles stay in memory.
const TILE_CACHE: usize = 160;

/// How long a tile that couldn't be had is left alone before it is tried
/// again.
const TILE_RETRY: Duration = Duration::from_secs(60);

/// At most this many names are set on the street map at once.
const MAX_LABELS: usize = 80;

/// How many drawn names are kept for the next frame.
const LABEL_CACHE: usize = 1_000;

/// Outline points closer than this many px to the last one drawn are
/// skipped: at world zoom most of the outline would fall onto one pixel.
const MIN_SEGMENT: f64 = 0.75;

/// Width in px of the halo around a name.
const HALO: f64 = 1.5;

/// A map tile ready to draw, and the names on it.
struct CachedTile {
    texture: gdk::Texture,
    labels: Rc<Vec<Label>>,
    /// The frame it was last drawn in, for dropping the stalest first.
    used: u64,
}

/// A name drawn once, with its size in px.
#[derive(Clone)]
struct LabelImage {
    texture: gdk::Texture,
    width: f64,
    height: f64,
}

/// The tiles drawn over the outline, from the basemap or the street map.
pub(super) struct TileLayer {
    tiles: Tiles,
    /// Whether they come from the street map.
    pub(super) online: bool,
    cache: HashMap<TileKey, CachedTile>,
    pending: HashSet<TileKey>,
    failed: HashMap<TileKey, Instant>,
    names: HashMap<(String, LabelClass), LabelImage>,
    frame: u64,
    /// Whether the cached tiles were drawn for a dark window.
    dark: bool,
}

impl TileLayer {
    pub(super) fn new(tiles: Tiles, online: bool, dark: bool) -> Self {
        Self {
            tiles,
            online,
            cache: HashMap::new(),
            pending: HashSet::new(),
            failed: HashMap::new(),
            names: HashMap::new(),
            frame: 0,
            dark,
        }
    }

    /// Device pixels per px the tiles are made at.
    pub(super) fn device_scale(&self) -> i32 {
        self.tiles.scale
    }

    /// Take in what the worker finished. Returns whether there is something
    /// new to draw.
    pub(super) fn finished(&mut self, done: Done) -> bool {
        match done {
            Done::Tile(mut raster) => {
                let key = raster.key;
                self.pending.remove(&key);
                if raster.dark != self.dark {
                    return false;
                }
                let labels = Rc::new(std::mem::take(&mut raster.labels));
                self.cache.insert(
                    key,
                    CachedTile {
                        texture: raster.texture(),
                        labels,
                        used: self.frame,
                    },
                );
                self.evict();
                true
            }
            Done::Failed(key) => {
                self.pending.remove(&key);
                self.failed.insert(key, Instant::now());
                false
            }
            Done::Dropped(key) => {
                self.pending.remove(&key);
                // It may be back on screen by now.
                true
            }
        }
    }

    /// The tile that stands for `key`: itself, or its nearest ancestor that
    /// is there.
    fn standing_in(&self, key: TileKey) -> Option<TileKey> {
        std::iter::successors(Some(key), |key| key.parent()).find(|k| self.cache.contains_key(k))
    }

    /// Whether [`Self::paint`] will cover the whole view, so that nothing has
    /// to be drawn under it.
    pub(super) fn covers(&self, view: View, size: Size, dark: bool) -> bool {
        let (min, max) = view.bounds(size);
        self.dark == dark
            && min.x >= 0.0
            && min.y >= 0.0
            && max.x <= 1.0
            && max.y <= 1.0
            && visible_tiles(view, size)
                .into_iter()
                .all(|key| self.standing_in(key).is_some())
    }

    /// Draw the map tiles on screen, asking for the missing ones and standing
    /// in their nearest ancestor meanwhile.
    pub(super) fn paint(&mut self, snapshot: &gtk4::Snapshot, view: View, size: Size, dark: bool) {
        if self.dark != dark {
            self.dark = dark;
            self.cache.clear();
            self.pending.clear();
            self.names.clear();
        }
        self.frame += 1;
        let mut keys = visible_tiles(view, size);
        let n = f64::from(1u32 << tile_zoom(view.scale));
        // The middle first: that is where the eye is.
        let middle = (view.center.x * n, view.center.y * n);
        let off =
            |k: &TileKey| (f64::from(k.x) + 0.5 - middle.0).hypot(f64::from(k.y) + 0.5 - middle.1);
        keys.sort_by(|a, b| off(a).total_cmp(&off(b)));
        self.tiles.set_wanted(keys.iter().copied().collect());

        let now = Instant::now();
        self.failed
            .retain(|_, at| now.duration_since(*at) < TILE_RETRY);
        for key in keys {
            if !self.cache.contains_key(&key)
                && !self.failed.contains_key(&key)
                && self.pending.insert(key)
            {
                self.tiles.request(key, dark);
            }
            let Some(from) = self.standing_in(key) else {
                continue;
            };
            let device = f64::from(self.tiles.scale.max(1));
            let own = tile_rect(key, view, size, device);
            let Some(tile) = self.cache.get_mut(&from) else {
                continue;
            };
            tile.used = self.frame;
            if from == key {
                snapshot.append_scaled_texture(&tile.texture, gsk::ScalingFilter::Linear, &own);
            } else {
                snapshot.push_clip(&own);
                snapshot.append_scaled_texture(
                    &tile.texture,
                    gsk::ScalingFilter::Linear,
                    &tile_rect(from, view, size, device),
                );
                snapshot.pop();
            }
        }
    }

    /// Drop the tiles drawn longest ago, down to [`TILE_CACHE`], never one
    /// drawn in the current frame.
    fn evict(&mut self) {
        if self.cache.len() <= TILE_CACHE {
            return;
        }
        let mut ages: Vec<(u64, TileKey)> = self
            .cache
            .iter()
            .filter(|(_, tile)| tile.used < self.frame)
            .map(|(key, tile)| (tile.used, *key))
            .collect();
        ages.sort_unstable_by_key(|(used, _)| *used);
        let excess = self.cache.len() - TILE_CACHE;
        for (_, key) in ages.into_iter().take(excess) {
            self.cache.remove(&key);
        }
    }

    /// Set the names of the tiles on screen, the most important first,
    /// leaving out any that would touch one already set or what is `taken`. The
    /// name of a town a marker stands on moves below the marker: the towns with
    /// photos are the ones worth naming.
    pub(super) fn paint_names(
        &mut self,
        snapshot: &gtk4::Snapshot,
        widget: &impl IsA<gtk4::Widget>,
        taken: &Taken,
        view: View,
        size: Size,
        colors: &Palette,
    ) {
        let z = tile_zoom(view.scale);
        let sources: HashSet<TileKey> = visible_tiles(view, size)
            .into_iter()
            .filter_map(|key| self.standing_in(key))
            .collect();
        let tiles: Vec<Rc<Vec<Label>>> = sources
            .iter()
            .filter_map(|key| self.cache.get(key))
            .map(|tile| tile.labels.clone())
            .collect();
        let mut seen = HashSet::new();
        let mut labels: Vec<&Label> = tiles
            .iter()
            .flat_map(|labels| labels.iter())
            .filter(|l| (l.class.min_zoom()..=l.class.max_zoom()).contains(&z))
            // The same name comes with every tile drawn from one data tile.
            .filter(|l| seen.insert((l.text.as_str(), l.x.to_bits(), l.y.to_bits())))
            .collect();
        labels.sort_by(|a, b| {
            a.class
                .cmp(&b.class)
                .then(a.rank.total_cmp(&b.rank))
                .then(a.text.cmp(&b.text))
        });

        if self.names.len() > LABEL_CACHE {
            self.names.clear();
        }
        let mut placed = taken.boxes.clone();
        let most = placed.len() + MAX_LABELS;
        for label in labels {
            if placed.len() >= most {
                break;
            }
            let at = World {
                x: label.x,
                y: label.y,
            };
            let (x, y) = view.to_screen(at, size);
            if x < 0.0 || y < 0.0 || x > size.0 || y > size.1 {
                continue;
            }
            let image = match self.names.get(&(label.text.clone(), label.class)) {
                Some(image) => image.clone(),
                None => {
                    let Some(image) = draw_name(widget, label, self.tiles.scale, colors) else {
                        continue;
                    };
                    self.names
                        .insert((label.text.clone(), label.class), image.clone());
                    image
                }
            };
            let (w, h) = (image.width, image.height);
            let Some((left, top)) = name_spot((x, y), (w, h), &taken.markers, &placed) else {
                continue;
            };
            placed.push((left, top, w, h));
            snapshot.append_texture(&image.texture, &rect(left, top, w, h));
        }
    }
}

/// Where the name of the town at `at` goes, `size` large: on the town, or
/// below the marker standing on it. `None` when it would touch a box in
/// `placed` or another marker.
fn name_spot(
    at: (f64, f64),
    (w, h): (f64, f64),
    markers: &[(f64, f64, f64)],
    placed: &[(f64, f64, f64, f64)],
) -> Option<(f64, f64)> {
    let left = at.0 - w / 2.0;
    let mut top = at.1 - h / 2.0;
    let covering = |top: f64| {
        markers
            .iter()
            .find(|&&(x, y, r)| (x.clamp(left, left + w) - x).hypot(y.clamp(top, top + h) - y) < r)
    };
    if let Some(&(x, y, r)) = covering(top) {
        // At the edge of the marker, the town is another one, and its name
        // below would be taken for the marker's.
        if (x - at.0).hypot(y - at.1) > r / 2.0 {
            return None;
        }
        // A little apart, so that rounding cannot leave the two touching.
        top = y + r + 1.0;
        if covering(top).is_some() {
            return None;
        }
    }
    let free = placed
        .iter()
        .all(|p| left >= p.0 + p.2 || p.0 >= left + w || top >= p.1 + p.3 || p.1 >= top + h);
    free.then_some((left, top))
}

/// Where on the map no name may go.
pub(super) struct Taken {
    /// The photo markers: their centres and radii.
    pub(super) markers: Vec<(f64, f64, f64)>,
    /// Left, top, width and height of the controls over the map.
    pub(super) boxes: Vec<(f64, f64, f64, f64)>,
}

pub(super) fn rect(x: f64, y: f64, width: f64, height: f64) -> graphene::Rect {
    graphene::Rect::new(x as f32, y as f32, width as f32, height as f32)
}

pub(super) fn color(rgb: u32) -> gdk::RGBA {
    let [_, r, g, b] = rgb.to_be_bytes().map(|c| f32::from(c) / 255.0);
    gdk::RGBA::new(r, g, b, 1.0)
}

/// Draw one name with its halo, for the texture it is kept as.
fn draw_name(
    widget: &impl IsA<gtk4::Widget>,
    label: &Label,
    device_scale: i32,
    colors: &Palette,
) -> Option<LabelImage> {
    use pango::{Style, Weight};
    let (points, weight, style) = match label.class {
        LabelClass::Country => (11.5, Weight::Bold, Style::Normal),
        LabelClass::State => (9.5, Weight::Normal, Style::Normal),
        LabelClass::City => (11.0, Weight::Semibold, Style::Normal),
        LabelClass::Town => (10.0, Weight::Semibold, Style::Normal),
        LabelClass::Village | LabelClass::Suburb => (9.0, Weight::Normal, Style::Normal),
        LabelClass::Hamlet => (8.5, Weight::Normal, Style::Normal),
        LabelClass::Water => (9.5, Weight::Normal, Style::Italic),
        LabelClass::Place(0) => (11.0, Weight::Semibold, Style::Normal),
        LabelClass::Place(1) => (10.0, Weight::Semibold, Style::Normal),
        LabelClass::Place(_) => (9.0, Weight::Medium, Style::Normal),
    };
    let layout = widget.create_pango_layout(Some(&label.text));
    let mut font = layout.context().font_description().unwrap_or_default();
    font.set_size((points * f64::from(pango::SCALE)) as i32);
    font.set_weight(weight);
    font.set_style(style);
    layout.set_font_description(Some(&font));
    let (_, logical) = layout.pixel_extents();
    let pad = HALO + 1.5;
    let width = f64::from(logical.width()) + 2.0 * pad;
    let height = f64::from(logical.height()) + 2.0 * pad;
    let device = f64::from(device_scale.max(1));
    let (w, h) = (
        (width * device).ceil() as i32,
        (height * device).ceil() as i32,
    );
    let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, w, h).ok()?;
    {
        let cr = cairo::Context::new(&surface).ok()?;
        cr.scale(device, device);
        cr.move_to(pad, pad);
        pangocairo::functions::layout_path(&cr, &layout);
        tiles::set_rgb(&cr, colors.halo, 0.85);
        cr.set_line_width(2.0 * HALO);
        cr.set_line_join(cairo::LineJoin::Round);
        cr.stroke_preserve().ok()?;
        let text = if label.class == LabelClass::Water {
            colors.water_text
        } else {
            colors.text
        };
        tiles::set_rgb(&cr, text, 1.0);
        cr.fill().ok()?;
    }
    surface.flush();
    let stride = surface.stride() as usize;
    let pixels = surface.data().ok()?.to_vec();
    let texture = gdk::MemoryTexture::new(
        w,
        h,
        tiles::CAIRO_FORMAT,
        &glib::Bytes::from_owned(pixels),
        stride,
    );
    Some(LabelImage {
        texture: texture.upcast(),
        width: f64::from(w) / device,
        height: f64::from(h) / device,
    })
}

/// Where `key` lies on screen, on whole device pixels so that neighbouring
/// tiles leave no seam.
fn tile_rect(key: TileKey, view: View, size: Size, device: f64) -> graphene::Rect {
    let n = f64::from(1u32 << key.z);
    let corner = |x: u32, y: u32| {
        let at = World {
            x: f64::from(x) / n,
            y: f64::from(y) / n,
        };
        let (x, y) = view.to_screen(at, size);
        ((x * device).round() / device, (y * device).round() / device)
    };
    let (left, top) = corner(key.x, key.y);
    let (right, bottom) = corner(key.x + 1, key.y + 1);
    rect(left, top, right - left, bottom - top)
}

/// The tile zoom whose tiles come closest to their own size on screen.
fn tile_zoom(scale: f64) -> u8 {
    (scale / TILE_EDGE).log2().round().clamp(0.0, 18.0) as u8
}

/// The tiles at the view's zoom that touch the screen.
fn visible_tiles(view: View, size: Size) -> Vec<TileKey> {
    let z = tile_zoom(view.scale);
    let n = 1u32 << z;
    let (min, max) = view.bounds(size);
    let range = |lo: f64, hi: f64| {
        let first = (lo * f64::from(n)).floor().clamp(0.0, f64::from(n - 1)) as u32;
        let last = (hi * f64::from(n)).floor().clamp(0.0, f64::from(n - 1)) as u32;
        first..=last
    };
    range(min.y, max.y)
        .flat_map(|y| range(min.x, max.x).map(move |x| TileKey { z, x, y }))
        .collect()
}

/// The built-in map: sea, land, coasts and country borders. It shows where
/// no tile has come.
pub(super) fn paint_outline(snapshot: &gtk4::Snapshot, view: View, size: Size, colors: &Palette) {
    let cr = snapshot.append_cairo(&rect(0.0, 0.0, size.0, size.1));
    let (min, max) = view.bounds(size);
    let visible = |ring: &&Ring| {
        ring.max.x >= min.x && ring.min.x <= max.x && ring.max.y >= min.y && ring.min.y <= max.y
    };
    let trace = |ring: &Ring, close: bool| {
        let mut last: Option<(f64, f64)> = None;
        for &point in &ring.points {
            let (x, y) = view.to_screen(point, size);
            match last {
                None => cr.move_to(x, y),
                Some((lx, ly)) if (x - lx).hypot(y - ly) < MIN_SEGMENT => continue,
                Some(_) => cr.line_to(x, y),
            }
            last = Some((x, y));
        }
        if close {
            cr.close_path();
        }
    };
    for ring in land().iter().filter(visible) {
        trace(ring, true);
    }
    tiles::set_rgb(&cr, colors.land, 1.0);
    let _ = cr.fill_preserve();
    tiles::set_rgb(&cr, colors.coast, 1.0);
    cr.set_line_width(0.75);
    let _ = cr.stroke();
    for line in borders().iter().filter(visible) {
        trace(line, false);
    }
    tiles::set_rgb(&cr, colors.border, 0.7);
    cr.set_line_join(cairo::LineJoin::Round);
    let _ = cr.stroke();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_come_closest_to_their_own_size() {
        assert_eq!(tile_zoom(256.0), 0);
        assert_eq!(tile_zoom(1_000.0), 2);
        assert_eq!(tile_zoom(1e12), 18);
        assert_eq!(tile_zoom(1.0), 0);
    }

    #[test]
    fn the_tiles_on_screen_reach_every_corner() {
        let view = View {
            center: World { x: 0.53, y: 0.33 },
            scale: 9_000.0,
        };
        let size = (800.0, 600.0);
        let keys = visible_tiles(view, size);
        let n = f64::from(1u32 << tile_zoom(view.scale));
        for corner in [(0.0, 0.0), (799.0, 0.0), (0.0, 599.0), (799.0, 599.0)] {
            let at = view.to_world(corner, size);
            let (x, y) = ((at.x * n) as u32, (at.y * n) as u32);
            assert!(keys.iter().any(|key| (key.x, key.y) == (x, y)));
        }
    }

    #[test]
    fn a_name_moves_below_the_marker_on_its_town() {
        let size = (60.0, 14.0);
        assert_eq!(
            name_spot((100.0, 100.0), size, &[], &[]),
            Some((70.0, 93.0))
        );
        // Radii and centres for which `y + r - y` rounds below `r`.
        for r in [27.3, 28.1, 31.7] {
            let marker = (100.4, 100.7, r);
            let (left, top) = name_spot((100.0, 100.0), size, &[marker], &[]).unwrap();
            assert_eq!(left, 70.0);
            assert!(top > 100.7 + r);
        }
    }

    #[test]
    fn a_name_gives_way_to_what_it_would_touch() {
        let size = (60.0, 14.0);
        let marker = (100.0, 100.0, 28.0);
        // The town of another marker's edge is not that marker's town.
        assert_eq!(name_spot((120.0, 100.0), size, &[marker], &[]), None);
        // Below its own marker sits the next one.
        let below = (100.0, 150.0, 28.0);
        assert_eq!(name_spot((100.0, 100.0), size, &[marker, below], &[]), None);
        let set = [(90.0, 90.0, 40.0, 14.0)];
        assert_eq!(name_spot((100.0, 100.0), size, &[], &set), None);
        assert!(name_spot((100.0, 120.0), size, &[], &set).is_some());
    }
}

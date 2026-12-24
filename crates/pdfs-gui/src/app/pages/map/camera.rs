//! Which part of the world the map shows, and how it moves. No GTK here.

use proton_gallery_rs::places::World;

/// What the map shows: which part of the world, at what size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct View {
    /// The world point at the middle of the widget.
    pub(super) center: World,
    /// px per world unit: the whole world is this wide on screen.
    pub(super) scale: f64,
}

/// The widget's size in px.
pub(super) type Size = (f64, f64);

impl View {
    /// The whole world, `scale` px wide.
    pub(super) fn world(scale: f64) -> Self {
        Self {
            center: World { x: 0.5, y: 0.5 },
            scale,
        }
    }

    pub(super) fn to_screen(self, p: World, (width, height): Size) -> (f64, f64) {
        (
            (p.x - self.center.x) * self.scale + width / 2.0,
            (p.y - self.center.y) * self.scale + height / 2.0,
        )
    }

    pub(super) fn to_world(self, (x, y): (f64, f64), (width, height): Size) -> World {
        World {
            x: self.center.x + (x - width / 2.0) / self.scale,
            y: self.center.y + (y - height / 2.0) / self.scale,
        }
    }

    /// The world's corners at the widget's top left and bottom right.
    pub(super) fn bounds(self, size: Size) -> (World, World) {
        (self.to_world((0.0, 0.0), size), self.to_world(size, size))
    }

    /// This view moved by a drag of `(dx, dy)` px.
    pub(super) fn dragged(self, dx: f64, dy: f64) -> Self {
        Self {
            center: World {
                x: self.center.x - dx / self.scale,
                y: self.center.y - dy / self.scale,
            },
            ..self
        }
    }

    /// This view at `scale`, with the world point under `at` staying there.
    pub(super) fn zoomed(self, at: (f64, f64), scale: f64, size: Size) -> Self {
        let under = self.to_world(at, size);
        Self {
            center: World {
                x: under.x - (at.0 - size.0 / 2.0) / scale,
                y: under.y - (at.1 - size.1 / 2.0) / scale,
            },
            scale,
        }
    }

    /// Keep the world on screen: the map can't be dragged off into nothing.
    pub(super) fn clamped(self, (width, height): Size, (min, max): (f64, f64)) -> Self {
        let scale = self.scale.clamp(min, max.max(min));
        Self {
            center: World {
                x: clamp_axis(self.center.x, width / 2.0 / scale),
                y: clamp_axis(self.center.y, height / 2.0 / scale),
            },
            scale,
        }
    }

    /// The view `t` of the way (0..1) from this one to `to`. The zoom runs
    /// evenly for the eye, and the point the two views have in common stays
    /// still, so a zoom about the pointer keeps what is under it.
    pub(super) fn towards(self, to: View, t: f64) -> Self {
        if t >= 1.0 {
            return to;
        }
        let ratio = to.scale / self.scale;
        let scale = self.scale * ratio.powf(t);
        // How far the centre has gone when the zoom has got this far.
        let moved = if (ratio - 1.0).abs() < 1e-6 {
            t
        } else {
            (1.0 - self.scale / scale) / (1.0 - self.scale / to.scale)
        };
        let mix = |a: f64, b: f64| a + (b - a) * moved;
        Self {
            center: World {
                x: mix(self.center.x, to.center.x),
                y: mix(self.center.y, to.center.y),
            },
            scale,
        }
    }

    /// The view framing the box `(min, max)` with `margin` px on every side.
    pub(super) fn framing((min, max): (World, World), margin: f64, (width, height): Size) -> Self {
        let room = |extent: f64| (extent - 2.0 * margin).max(1.0);
        let span = |lo: f64, hi: f64| (hi - lo).max(1e-9);
        Self {
            center: World {
                x: (min.x + max.x) / 2.0,
                y: (min.y + max.y) / 2.0,
            },
            scale: (room(width) / span(min.x, max.x)).min(room(height) / span(min.y, max.y)),
        }
    }
}

/// Keep `center` so that half a view, `half`, either side stays inside 0..1 —
/// or centred, when the view is wider than the world.
fn clamp_axis(center: f64, half: f64) -> f64 {
    if half * 2.0 >= 1.0 {
        0.5
    } else {
        center.clamp(half, 1.0 - half)
    }
}

/// The box around `points`, or `None` when there are none.
pub(super) fn bounds_of(points: impl IntoIterator<Item = World>) -> Option<(World, World)> {
    points.into_iter().fold(None, |bounds, p| {
        let (lo, hi) = bounds.unwrap_or((p, p));
        Some((
            World {
                x: lo.x.min(p.x),
                y: lo.y.min(p.y),
            },
            World {
                x: hi.x.max(p.x),
                y: hi.y.max(p.y),
            },
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proton_gallery_rs::places::project;

    const SIZE: Size = (800.0, 600.0);

    fn near(a: World, b: World) -> bool {
        (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9
    }

    #[test]
    fn a_zoom_keeps_what_is_under_the_pointer() {
        let view = View {
            center: project(52.5, 13.4),
            scale: 5_000.0,
        };
        let at = (120.0, 450.0);
        let under = view.to_world(at, SIZE);
        let zoomed = view.zoomed(at, 20_000.0, SIZE);
        assert!(near(zoomed.to_world(at, SIZE), under));
        // On every frame in between as well.
        for step in 0..=10 {
            let frame = view.towards(zoomed, f64::from(step) / 10.0);
            assert!(near(frame.to_world(at, SIZE), under), "step {step}");
        }
    }

    #[test]
    fn a_move_starts_and_ends_where_it_should() {
        let from = View {
            center: World { x: 0.2, y: 0.3 },
            scale: 1_000.0,
        };
        let to = View {
            center: World { x: 0.6, y: 0.4 },
            scale: 1_000.0,
        };
        assert_eq!(from.towards(to, 0.0), from);
        assert_eq!(from.towards(to, 1.0), to);
        assert!(near(
            from.towards(to, 0.5).center,
            World { x: 0.4, y: 0.35 }
        ));
    }

    #[test]
    fn the_map_cannot_be_dragged_off_the_world() {
        let view = View::world(4_000.0).dragged(1e6, -1e6);
        let (min, max) = view.clamped(SIZE, (800.0, 1e6)).bounds(SIZE);
        assert!(min.x >= 0.0 && max.y <= 1.0);
        // Wider than the world: centred.
        let whole = View::world(300.0).dragged(50.0, 0.0);
        assert_eq!(whole.clamped(SIZE, (300.0, 1e6)).center.x, 0.5);
    }

    #[test]
    fn framing_shows_every_point_inside_the_margin() {
        let points = [
            project(52.52, 13.4),
            project(38.7, -9.1),
            project(59.9, 10.7),
        ];
        let view = View::framing(bounds_of(points).unwrap(), 60.0, SIZE);
        for point in points {
            let (x, y) = view.to_screen(point, SIZE);
            assert!((59.0..=741.0).contains(&x) && (59.0..=541.0).contains(&y));
        }
        assert!(bounds_of([]).is_none());
    }
}

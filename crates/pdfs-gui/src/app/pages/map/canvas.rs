//! The widget the map is drawn on.
//!
//! A `GtkDrawingArea` hands out a cairo surface as large as the widget, drawn
//! by the processor and uploaded whole for every frame. This hands out the
//! snapshot instead, so tiles and photos stay textures on the graphics card
//! and dragging the map only moves them.

use gtk4::glib;
use gtk4::subclass::prelude::*;
use std::cell::RefCell;

type Paint = Box<dyn Fn(&gtk4::Snapshot)>;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Canvas {
        pub(super) paint: RefCell<Option<Paint>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Canvas {
        const NAME: &'static str = "PdfsMapCanvas";
        type Type = super::Canvas;
        type ParentType = gtk4::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("map");
            klass.set_accessible_role(gtk4::AccessibleRole::Img);
        }
    }

    impl ObjectImpl for Canvas {}

    impl WidgetImpl for Canvas {
        fn snapshot(&self, snapshot: &gtk4::Snapshot) {
            if let Some(paint) = self.paint.borrow().as_ref() {
                paint(snapshot);
            }
        }
    }
}

glib::wrapper! {
    pub struct Canvas(ObjectSubclass<imp::Canvas>)
        @extends gtk4::Widget,
        @implements gtk4::Accessible, gtk4::Buildable, gtk4::ConstraintTarget;
}

impl Canvas {
    pub(super) fn new() -> Self {
        glib::Object::builder().build()
    }

    /// `paint` draws the widget, from its top left corner.
    pub(super) fn connect_paint(&self, paint: impl Fn(&gtk4::Snapshot) + 'static) {
        self.imp().paint.replace(Some(Box::new(paint)));
    }
}

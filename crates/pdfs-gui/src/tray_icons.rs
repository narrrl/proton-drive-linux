//! The tray's own status icons, drawn from the app icon's folder.
//!
//! The packages install them into the hicolor theme. The tray also writes
//! them to a directory of its own at start and names it as the item's
//! `IconThemePath`, so a build run from source, or a panel that does not
//! read the system theme again after an update, still finds them.

use std::path::Path;

macro_rules! icon {
    ($state:literal, $style:literal) => {
        (
            concat!("io.narl.proton-drive-linux-tray-", $state, "-", $style),
            include_str!(concat!(
                "../resources/icons/tray/io.narl.proton-drive-linux-tray-",
                $state,
                "-",
                $style,
                ".svg"
            )),
        )
    };
    ($state:literal) => {
        [
            icon!($state, "symbolic"),
            icon!($state, "light"),
            icon!($state, "dark"),
        ]
    };
}

/// Every icon, by name, with its SVG: each state in each
/// [`TrayIconStyle`](pdfs_core::config::TrayIconStyle).
pub const ICONS: [[(&str, &str); 3]; 7] = [
    icon!("synced"),
    icon!("syncing"),
    icon!("paused"),
    icon!("offline"),
    icon!("attention"),
    icon!("session-expired"),
    icon!("disconnected"),
];

/// The icons as one list.
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    ICONS.into_iter().flatten()
}

/// The name of the icon for `state` in `style`.
pub fn name(state: &str, style: pdfs_core::config::TrayIconStyle) -> String {
    format!(
        "io.narl.proton-drive-linux-tray-{state}-{}",
        style.icon_suffix()
    )
}

/// A theme index just big enough for one scalable status directory.
const INDEX: &str = "[Icon Theme]\nName=Hicolor\nComment=Proton Drive tray icons\n\
Directories=scalable/status\n\n[scalable/status]\nSize=16\nMinSize=8\nMaxSize=512\n\
Type=Scalable\nContext=Status\n";

/// Write the icons under `base`: as a hicolor theme, which KDE looks for in
/// an `IconThemePath`, and loose, which GTK hosts also accept. A file that
/// already holds the right bytes is left alone.
pub fn install(base: &Path) -> std::io::Result<()> {
    let status = base.join("hicolor/scalable/status");
    std::fs::create_dir_all(&status)?;
    write_if_changed(&base.join("hicolor/index.theme"), INDEX)?;
    for (name, svg) in all() {
        let file = format!("{name}.svg");
        write_if_changed(&status.join(&file), svg)?;
        write_if_changed(&base.join(&file), svg)?;
    }
    Ok(())
}

fn write_if_changed(path: &Path, contents: &str) -> std::io::Result<()> {
    if std::fs::read(path).is_ok_and(|have| have == contents.as_bytes()) {
        return Ok(());
    }
    std::fs::write(path, contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    use pdfs_core::config::TrayIconStyle;

    /// The states the tray has an icon for, as they appear in the icon names.
    const STATES: [&str; 7] = [
        "synced",
        "syncing",
        "paused",
        "offline",
        "attention",
        "session-expired",
        "disconnected",
    ];

    #[test]
    fn every_icon_is_one_recolourable_path() {
        for (name, svg) in all() {
            assert_eq!(svg.matches("<path").count(), 1, "{name}");
            for banned in ["stroke", "mask", "opacity", "<circle", "<rect"] {
                assert!(!svg.contains(banned), "{name} has {banned}");
            }
        }
    }

    #[test]
    fn only_symbolic_icons_ask_the_panel_to_recolour_them() {
        for (name, svg) in all() {
            let symbolic = name.ends_with("-symbolic");
            assert_eq!(svg.contains("ColorScheme-Text"), symbolic, "{name}");
            assert_eq!(svg.contains("currentColor"), symbolic, "{name}");
        }
    }

    #[test]
    fn every_state_has_an_icon_in_every_style() {
        for state in STATES {
            for style in [
                TrayIconStyle::Automatic,
                TrayIconStyle::Light,
                TrayIconStyle::Dark,
            ] {
                let name = name(state, style);
                assert!(all().any(|(n, _)| n == name), "{name}");
            }
        }
        assert_eq!(all().count(), STATES.len() * 3);
    }

    #[test]
    fn a_light_icon_is_light_and_a_dark_icon_is_dark() {
        for state in STATES {
            let svg = |style| all().find(|(n, _)| *n == name(state, style)).unwrap().1;
            assert!(svg(TrayIconStyle::Light).contains(r##"fill="#ffffff""##));
            assert!(svg(TrayIconStyle::Dark).contains(r##"fill="#2e3436""##));
        }
    }

    #[test]
    fn install_writes_a_theme_and_loose_copies() {
        let dir = std::env::temp_dir().join(format!("pdfs-tray-icons-{}", std::process::id()));
        install(&dir).unwrap();
        install(&dir).unwrap();
        assert!(dir.join("hicolor/index.theme").is_file());
        for (name, svg) in all() {
            let themed = dir.join(format!("hicolor/scalable/status/{name}.svg"));
            assert_eq!(std::fs::read_to_string(themed).unwrap(), svg);
            assert!(dir.join(format!("{name}.svg")).is_file());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

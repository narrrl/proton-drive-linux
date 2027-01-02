//! How a Drive name becomes a local name on each platform, and back.
//!
//! Drive accepts names that a local filesystem cannot hold. On Linux that is
//! only a name with `/` or NUL in it, `.` and `..`, or one longer than 255
//! bytes. Windows refuses far more: the device names (`CON`, `NUL`, `COM1`,
//! ...), a trailing dot or space, `<>:"/\|?*` and control characters. It also
//! compares names without case, so `a.txt` and `A.txt`, two different Drive
//! items, would be one file there.
//!
//! Each remote item gets one of two outcomes, decided here and nowhere else:
//!
//! - a local name. On Windows a name it cannot hold is escaped, and the
//!   escape decodes back to the exact Drive name ([`Platform::decode`]).
//! - left out, with the reason ([`Omitted`]), for the adapter to report.
//!
//! [`Listing`] makes that decision for one folder, because a case-only pair
//! can only be seen with all siblings at hand. It maps every local name it
//! hands out back to the uid it was made for, so an edit or a delete through
//! a local name reaches that uid and no other.
//!
//! # The Windows escape
//!
//! The scheme is the one rclone uses, so a user who knows it from there
//! reads the same names here:
//!
//! - `<>:"/\|?*` become their full-width forms `＜＞：＂／＼｜？＊`, and the
//!   control characters U+0000 to U+001F become the control pictures U+2400
//!   to U+241F.
//! - A trailing `.` becomes `．` (U+FF0E), a trailing space `␠` (U+2420).
//! - A character from this replacement set that is in the Drive name
//!   already is quoted with `‛` (U+201B), and so is `‛` itself. That keeps
//!   the escape reversible: an unquoted replacement character always came
//!   from the escape.
//! - A device name gets a leading `‛`: `CON.txt` becomes `‛CON.txt`.
//! - Within a case-only group of siblings, the item whose uid sorts first
//!   keeps its name. Each other one gets `‛~` and a tag of eight hex digits
//!   from its uid before the extension: `A‛~1b2c3d4e.txt`.
//!
//! Neither NTFS nor ext4 normalizes Unicode, so an NFC and an NFD spelling of
//! one name are two names on both platforms, as on Drive, and both are kept.

use std::collections::HashMap;
use std::fmt::Display;

use pdfs_core::control::WindowsNameProblem;

/// The quote character of the Windows escape: U+201B SINGLE HIGH-REVERSED-9
/// QUOTATION MARK.
const QUOTE: char = '\u{201B}';
/// Marks a case-collision tag after [`QUOTE`].
const TAG: char = '~';
/// Hex digits in a case-collision tag.
const TAG_LEN: usize = 8;
/// What stands for a trailing `.` on Windows.
const DOT: char = '\u{FF0E}';
/// What stands for a trailing space on Windows.
const SPACE: char = '\u{2420}';
/// The longest name either platform holds: 255 bytes on Linux, 255 UTF-16
/// units on Windows.
const MAX_NAME: usize = 255;

/// The names Windows reserves for devices, with any extension, in any case.
const DEVICES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "COM0", "COM1", "COM2", "COM3", "COM4",
    "COM5", "COM6", "COM7", "COM8", "COM9", "COM¹", "COM²", "COM³", "LPT0", "LPT1", "LPT2", "LPT3",
    "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "LPT¹", "LPT²", "LPT³",
];

/// The filesystem rules a local name has to follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Any byte but `/` and NUL, up to 255 bytes, case-sensitive.
    Linux,
    /// NTFS through the Win32 API: the escape above, up to 255 UTF-16 units,
    /// case-insensitive.
    Windows,
}

/// Why a Drive item gets no local name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unrepresentable {
    /// The Drive name is empty.
    Empty,
    /// `.` or `..`, which Linux reserves for the folder itself and its parent.
    Reserved,
    /// A `/` or NUL, which no Linux name can hold.
    Separator,
    /// Longer than 255 bytes on Linux or 255 UTF-16 units on Windows, after
    /// the escape.
    TooLong,
    /// Another sibling holds the same local name, and this platform has no
    /// escape for it: an exact duplicate on Linux, or a tag that collides.
    Collision,
}

/// A Drive item a [`Listing`] leaves out, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Omitted<U> {
    pub uid: U,
    pub name: String,
    pub reason: Unrepresentable,
}

impl Platform {
    /// The platform this build runs on.
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// The local name for a Drive name, without regard to its siblings.
    ///
    /// [`Listing`] adds what siblings decide: a case-only pair on Windows,
    /// and exact duplicates.
    pub fn encode(self, remote: &str) -> Result<String, Unrepresentable> {
        if remote.is_empty() {
            return Err(Unrepresentable::Empty);
        }
        let local = match self {
            Self::Linux => {
                if remote == "." || remote == ".." {
                    return Err(Unrepresentable::Reserved);
                }
                if remote.contains(['/', '\0']) {
                    return Err(Unrepresentable::Separator);
                }
                remote.to_owned()
            }
            Self::Windows => windows_encode(remote),
        };
        if self.fits(&local) {
            Ok(local)
        } else {
            Err(Unrepresentable::TooLong)
        }
    }

    /// The Drive name for a local name: the inverse of [`encode`](Self::encode)
    /// and of the case-collision tag.
    ///
    /// `decode(encode(n)) == n` for every name `encode` accepts. A name typed
    /// by hand may hold replacement characters without a quote. They decode
    /// as if the escape had made them, so `encode(decode(l))` can differ from
    /// `l`; the adapter then renames the local item to the canonical form.
    pub fn decode(self, local: &str) -> String {
        match self {
            Self::Linux => local.to_owned(),
            Self::Windows => windows_decode(local),
        }
    }

    /// Whether `local` is within this platform's length limit.
    fn fits(self, local: &str) -> bool {
        match self {
            Self::Linux => local.len() <= MAX_NAME,
            Self::Windows => local.encode_utf16().count() <= MAX_NAME,
        }
    }

    /// The key under which this platform's filesystem compares names.
    ///
    /// NTFS compares through an upcase table of one-to-one mappings. Per
    /// character upper case, where it maps to one character, stands in for
    /// that table: `ß` stays `ß`, as on NTFS, rather than becoming `SS`.
    fn fold(self, local: &str) -> String {
        match self {
            Self::Linux => local.to_owned(),
            Self::Windows => local
                .chars()
                .map(|c| {
                    let mut upper = c.to_uppercase();
                    match (upper.next(), upper.next()) {
                        (Some(u), None) => u,
                        _ => c,
                    }
                })
                .collect(),
        }
    }
}

/// The local names of one folder's items, and the way back to their uids.
#[derive(Debug, Clone)]
pub struct Listing<U> {
    platform: Platform,
    /// `(uid, Drive name, local name)` of every item shown, in uid order.
    shown: Vec<(U, String, String)>,
    /// Index into `shown` by the platform's comparison key of the local name.
    by_key: HashMap<String, usize>,
    omitted: Vec<Omitted<U>>,
}

impl<U: Clone + Eq + Display> Listing<U> {
    /// Decide the local name of every item in one folder.
    ///
    /// The result depends only on the set of items, not their order. Within
    /// a group that would share a local name, the uid that sorts first, by
    /// its text form, keeps the plain name.
    pub fn new(platform: Platform, items: impl IntoIterator<Item = (U, String)>) -> Self {
        let mut items: Vec<(String, U, String)> = items
            .into_iter()
            .map(|(uid, name)| (uid.to_string(), uid, name))
            .collect();
        items.sort_by(|a, b| a.0.cmp(&b.0));

        let mut listing = Self {
            platform,
            shown: Vec::with_capacity(items.len()),
            by_key: HashMap::with_capacity(items.len()),
            omitted: Vec::new(),
        };
        // Plain names first, so a tagged name never takes a plain one's place.
        let mut second = Vec::new();
        for (text, uid, name) in items {
            match platform.encode(&name) {
                Err(reason) => listing.omit(uid, name, reason),
                Ok(local) => {
                    let key = platform.fold(&local);
                    if listing.by_key.contains_key(&key) {
                        second.push((text, uid, name, local));
                    } else {
                        listing.show(uid, name, local, key);
                    }
                }
            }
        }
        for (text, uid, name, local) in second {
            let tagged = match platform {
                Platform::Linux => None,
                Platform::Windows => Some(with_tag(&local, &text)),
            };
            match tagged {
                Some(tagged) if !platform.fits(&tagged) => {
                    listing.omit(uid, name, Unrepresentable::TooLong)
                }
                Some(tagged) if !listing.by_key.contains_key(&platform.fold(&tagged)) => {
                    let key = platform.fold(&tagged);
                    listing.show(uid, name, tagged, key);
                }
                _ => listing.omit(uid, name, Unrepresentable::Collision),
            }
        }
        listing
    }

    fn show(&mut self, uid: U, name: String, local: String, key: String) {
        self.by_key.insert(key, self.shown.len());
        self.shown.push((uid, name, local));
    }

    fn omit(&mut self, uid: U, name: String, reason: Unrepresentable) {
        self.omitted.push(Omitted { uid, name, reason });
    }

    /// The uid behind a local name, as this platform's filesystem would
    /// match it: exactly on Linux, without case on Windows.
    pub fn uid(&self, local: &str) -> Option<&U> {
        let index = self.by_key.get(&self.platform.fold(local))?;
        Some(&self.shown[*index].0)
    }

    /// The local name of a uid, if it is shown.
    pub fn local_name(&self, uid: &U) -> Option<&str> {
        self.shown
            .iter()
            .find(|(shown, _, _)| shown == uid)
            .map(|(_, _, local)| local.as_str())
    }

    /// Every shown item as `(uid, Drive name, local name)`.
    pub fn shown(&self) -> impl Iterator<Item = (&U, &str, &str)> {
        self.shown
            .iter()
            .map(|(uid, name, local)| (uid, name.as_str(), local.as_str()))
    }

    /// The items left out, for the adapter to report.
    pub fn omitted(&self) -> &[Omitted<U>] {
        &self.omitted
    }
}

/// The paths of a tree that Windows cannot hold as they are, in path order.
///
/// `paths` are relative, with `/` between names, and hold every folder as a
/// path of its own: each is judged by its last name. Of names that differ only
/// in case, all are named.
pub fn windows_problems<'a>(
    paths: impl IntoIterator<Item = &'a str>,
) -> Vec<(&'a str, WindowsNameProblem)> {
    let mut problems = Vec::new();
    let mut same: HashMap<(&str, String), Vec<&str>> = HashMap::new();
    for path in paths {
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
        if name.is_empty() {
            continue;
        }
        if let Some(problem) = windows_problem(name) {
            problems.push((path, problem));
        } else {
            same.entry((parent, Platform::Windows.fold(name)))
                .or_default()
                .push(path);
        }
    }
    for group in same.into_values().filter(|group| group.len() > 1) {
        problems.extend(
            group
                .into_iter()
                .map(|path| (path, WindowsNameProblem::SameButForCase)),
        );
    }
    problems.sort_unstable_by_key(|(path, _)| *path);
    problems
}

fn windows_problem(name: &str) -> Option<WindowsNameProblem> {
    if is_device(name) {
        Some(WindowsNameProblem::Reserved)
    } else if name.chars().any(|c| windows_replacement(c).is_some()) {
        Some(WindowsNameProblem::Character)
    } else if name.ends_with(['.', ' ']) {
        Some(WindowsNameProblem::Ending)
    } else if !Platform::Windows.fits(name) {
        Some(WindowsNameProblem::TooLong)
    } else {
        None
    }
}

/// The full-width or picture character the Windows escape puts in place of
/// `c` anywhere in a name, if `c` needs one.
fn windows_replacement(c: char) -> Option<char> {
    Some(match c {
        '<' => '＜',
        '>' => '＞',
        ':' => '：',
        '"' => '＂',
        '/' => '／',
        '\\' => '＼',
        '|' => '｜',
        '?' => '？',
        '*' => '＊',
        '\0'..='\u{1F}' => char::from_u32(0x2400 + c as u32)?,
        _ => return None,
    })
}

/// The inverse of [`windows_replacement`], with the trailing forms.
fn windows_original(c: char) -> Option<char> {
    Some(match c {
        '＜' => '<',
        '＞' => '>',
        '：' => ':',
        '＂' => '"',
        '／' => '/',
        '＼' => '\\',
        '｜' => '|',
        '？' => '?',
        '＊' => '*',
        DOT => '.',
        SPACE => ' ',
        '\u{2400}'..='\u{241F}' => char::from_u32(c as u32 - 0x2400)?,
        _ => return None,
    })
}

/// Whether a device name: the part before the first dot, without trailing
/// spaces, in any case.
fn is_device(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    DEVICES
        .iter()
        .any(|device| device.eq_ignore_ascii_case(base))
}

fn windows_encode(remote: &str) -> String {
    let mut local = String::with_capacity(remote.len() + 4);
    if is_device(remote) {
        local.push(QUOTE);
    }
    let last = remote.chars().count() - 1;
    for (i, c) in remote.chars().enumerate() {
        if c == QUOTE || windows_original(c).is_some() {
            local.push(QUOTE);
            local.push(c);
        } else if let Some(r) = windows_replacement(c) {
            local.push(r);
        } else if i == last && c == '.' {
            local.push(DOT);
        } else if i == last && c == ' ' {
            local.push(SPACE);
        } else {
            local.push(c);
        }
    }
    local
}

fn windows_decode(local: &str) -> String {
    let mut remote = String::with_capacity(local.len());
    let mut chars = local.chars().peekable();
    while let Some(c) = chars.next() {
        if c != QUOTE {
            remote.push(windows_original(c).unwrap_or(c));
            continue;
        }
        match chars.peek().copied() {
            Some(TAG) if is_tag(chars.clone().skip(1)) => {
                for _ in 0..=TAG_LEN {
                    chars.next();
                }
            }
            // A quoted character, or the mark of a device name, which is
            // always a letter and so stands for itself.
            Some(_) => remote.extend(chars.next()),
            None => remote.push(QUOTE),
        }
    }
    remote
}

/// Whether the next characters are the hex digits of a tag.
fn is_tag(mut chars: impl Iterator<Item = char>) -> bool {
    (0..TAG_LEN).all(|_| chars.next().is_some_and(|c| c.is_ascii_hexdigit()))
}

/// `local` with the case-collision tag of `uid` before its extension.
fn with_tag(local: &str, uid: &str) -> String {
    let tag = format!("{QUOTE}{TAG}{:08x}", fnv1a(uid.as_bytes()) as u32);
    match local.rfind('.').filter(|&dot| dot > 0) {
        Some(dot) => format!("{}{tag}{}", &local[..dot], &local[dot..]),
        None => format!("{local}{tag}"),
    }
}

/// 64-bit FNV-1a: stable across builds and Rust versions, unlike the
/// standard library's hasher, so a tag survives a restart.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &b| {
        (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_windows_cannot_hold_are_found_with_the_reason() {
        use WindowsNameProblem::*;
        let long = "x".repeat(256);
        let paths = [
            "notes.txt",
            "a: b/fine.txt",
            "a: b",
            "sub/CON.txt",
            "sub/ends.",
            "sub/ends ",
            "sub/Readme",
            "sub/README",
            "other/readme",
            "console.txt",
            // A full-width colon is a name like any other.
            "a： b",
            &long,
        ];
        assert_eq!(
            windows_problems(paths),
            [
                ("a: b", Character),
                ("sub/CON.txt", Reserved),
                ("sub/README", SameButForCase),
                ("sub/Readme", SameButForCase),
                ("sub/ends ", Ending),
                ("sub/ends.", Ending),
                (long.as_str(), TooLong),
            ]
        );
    }

    /// What Windows itself refuses, checked separately from the escape.
    fn windows_accepts(local: &str) -> bool {
        !local.is_empty()
            && local.encode_utf16().count() <= MAX_NAME
            && !local.contains(|c: char| "<>:\"/\\|?*".contains(c) || c < ' ')
            && !local.ends_with(['.', ' '])
            && !is_device(local)
    }

    fn listing(platform: Platform, items: &[(&str, &str)]) -> Listing<String> {
        Listing::new(
            platform,
            items
                .iter()
                .map(|(uid, name)| (uid.to_string(), name.to_string())),
        )
    }

    /// Every shown name decodes to its Drive name, is one Windows accepts,
    /// and leads back to its own uid, in any case.
    fn assert_round_trips(listing: &Listing<String>) {
        for (uid, name, local) in listing.shown() {
            assert_eq!(Platform::Windows.decode(local), name, "{local:?}");
            assert!(windows_accepts(local), "{local:?}");
            assert_eq!(listing.uid(local), Some(uid), "{local:?}");
            assert_eq!(listing.uid(&local.to_lowercase()), Some(uid), "{local:?}");
            assert_eq!(listing.local_name(uid), Some(local));
        }
    }

    #[test]
    fn device_names_get_a_leading_quote_in_any_case_and_with_any_extension() {
        for (remote, local) in [
            ("CON", "‛CON"),
            ("nul.txt", "‛nul.txt"),
            ("Com1.tar.gz", "‛Com1.tar.gz"),
            ("LPT²", "‛LPT²"),
            ("AUX .txt", "‛AUX .txt"),
            ("conin$", "‛conin$"),
        ] {
            assert_eq!(Platform::Windows.encode(remote).as_deref(), Ok(local));
            assert_eq!(Platform::Windows.decode(local), remote);
        }
        // Only the whole base is a device name.
        for plain in ["CONSOLE", "COM10", "xNUL", "CON_x.txt"] {
            assert_eq!(Platform::Windows.encode(plain).as_deref(), Ok(plain));
        }
    }

    #[test]
    fn a_trailing_dot_or_space_is_replaced_and_comes_back() {
        for (remote, local) in [
            ("notes.", "notes．"),
            ("notes ", "notes␠"),
            ("a..", "a.．"),
            (". ", ".␠"),
            (".", "．"),
            ("..", ".．"),
            ("dir .", "dir ．"),
        ] {
            assert_eq!(Platform::Windows.encode(remote).as_deref(), Ok(local));
            assert_eq!(Platform::Windows.decode(local), remote);
        }
        // Inside a name they stay.
        assert_eq!(Platform::Windows.encode("a. b.c").as_deref(), Ok("a. b.c"));
    }

    #[test]
    fn forbidden_characters_become_full_width_and_come_back() {
        let remote = "a<b>c:d\"e/f\\g|h?i*j\u{1}k\tl";
        let local = Platform::Windows.encode(remote).expect("representable");
        assert_eq!(local, "a＜b＞c：d＂e／f＼g｜h？i＊j\u{2401}k\u{2409}l");
        assert!(windows_accepts(&local));
        assert_eq!(Platform::Windows.decode(&local), remote);
    }

    /// A Drive name that already holds a replacement character, or the quote,
    /// must not decode to something else.
    #[test]
    fn replacement_characters_already_in_a_name_are_quoted() {
        for (remote, local) in [
            ("a：b", "a‛：b"),
            ("‛", "‛‛"),
            ("x．", "x‛．"),
            ("‛CON", "‛‛CON"),
            ("A‛~0123abcd.txt", "A‛‛~0123abcd.txt"),
        ] {
            assert_eq!(Platform::Windows.encode(remote).as_deref(), Ok(local));
            assert_eq!(Platform::Windows.decode(local), remote);
        }
    }

    #[test]
    fn a_case_only_pair_keeps_both_items_and_each_name_reaches_its_own_uid() {
        let listing = listing(
            Platform::Windows,
            &[
                ("v~2", "Report.txt"),
                ("v~1", "report.txt"),
                ("v~3", "REPORT.TXT"),
            ],
        );
        assert!(listing.omitted().is_empty());
        assert_round_trips(&listing);
        // The uid that sorts first keeps the plain name.
        assert_eq!(listing.local_name(&"v~1".into()), Some("report.txt"));
        let tagged = listing.local_name(&"v~2".into()).expect("shown");
        assert!(
            tagged.starts_with("Report‛~") && tagged.ends_with(".txt"),
            "{tagged}"
        );
        // The plain name in any case is the keeper's, never a tagged item's.
        assert_eq!(listing.uid("REPORT.txt"), Some(&"v~1".to_string()));
    }

    #[test]
    fn the_decision_does_not_depend_on_listing_order() {
        let items = [("v~b", "a.txt"), ("v~a", "A.txt"), ("v~c", "CON")];
        let forward = listing(Platform::Windows, &items);
        let mut reversed = items;
        reversed.reverse();
        let backward = listing(Platform::Windows, &reversed);
        for (uid, _, local) in forward.shown() {
            assert_eq!(backward.local_name(uid), Some(local));
        }
    }

    #[test]
    fn nfc_and_nfd_spellings_are_two_names_on_both_platforms() {
        let nfc = "caf\u{e9}.txt";
        let nfd = "cafe\u{301}.txt";
        for platform in [Platform::Linux, Platform::Windows] {
            let listing = listing(platform, &[("v~1", nfc), ("v~2", nfd)]);
            assert!(listing.omitted().is_empty(), "{platform:?}");
            assert_eq!(listing.uid(nfc), Some(&"v~1".to_string()));
            assert_eq!(listing.uid(nfd), Some(&"v~2".to_string()));
        }
    }

    #[test]
    fn the_length_limit_counts_bytes_on_linux_and_utf16_units_on_windows() {
        // 255 characters of two bytes each: too long for Linux, fine for Windows.
        let umlauts = "ä".repeat(255);
        assert_eq!(
            Platform::Linux.encode(&umlauts),
            Err(Unrepresentable::TooLong)
        );
        assert!(Platform::Windows.encode(&umlauts).is_ok());
        // An emoji is two UTF-16 units: 128 of them are 256.
        let emoji = "😀".repeat(128);
        assert_eq!(
            Platform::Windows.encode(&emoji),
            Err(Unrepresentable::TooLong)
        );
        assert!(Platform::Windows.encode(&"😀".repeat(127)).is_ok());
        // The escape counts: 255 units that need one quote no longer fit.
        let quoted = format!("{}：", "a".repeat(254));
        assert_eq!(
            Platform::Windows.encode(&quoted),
            Err(Unrepresentable::TooLong)
        );
        assert_eq!(
            Platform::Linux.encode(&"a".repeat(255)).map(|n| n.len()),
            Ok(255)
        );
    }

    /// A tag that would push a name past the limit leaves the item out
    /// instead of shortening the name into something ambiguous.
    #[test]
    fn a_tagged_name_past_the_limit_is_left_out_and_reported() {
        let long = format!("{}.txt", "a".repeat(250));
        let upper = long.to_uppercase();
        let listing = listing(Platform::Windows, &[("v~1", &long), ("v~2", &upper)]);
        assert_eq!(listing.local_name(&"v~1".into()), Some(long.as_str()));
        assert_eq!(listing.uid(&upper), Some(&"v~1".to_string()));
        assert_eq!(
            listing.omitted(),
            [Omitted {
                uid: "v~2".to_string(),
                name: upper.clone(),
                reason: Unrepresentable::TooLong
            }]
        );
    }

    #[test]
    fn linux_keeps_every_name_it_can_hold_and_reports_the_rest() {
        let listing = listing(
            Platform::Linux,
            &[
                ("v~1", "CON"),
                ("v~2", "a:b?"),
                ("v~3", "trailing. "),
                ("v~4", "a/b"),
                ("v~5", ".."),
                ("v~6", ""),
                ("v~7", "Report"),
                ("v~8", "report"),
                ("v~9", "report"),
            ],
        );
        for (uid, name, local) in listing.shown() {
            assert_eq!(name, local);
            assert_eq!(listing.uid(local), Some(uid));
        }
        assert_eq!(listing.shown().count(), 5);
        let reasons: Vec<_> = listing
            .omitted()
            .iter()
            .map(|o| (o.uid.as_str(), o.reason))
            .collect();
        assert_eq!(
            reasons,
            [
                ("v~4", Unrepresentable::Separator),
                ("v~5", Unrepresentable::Reserved),
                ("v~6", Unrepresentable::Empty),
                ("v~9", Unrepresentable::Collision),
            ]
        );
        // Linux compares with case.
        assert_eq!(listing.uid("REPORT"), None);
    }

    /// Every name of up to four characters from an alphabet of the hard
    /// cases encodes to a name Windows accepts and decodes back to itself.
    #[test]
    fn the_windows_escape_round_trips_every_short_name() {
        let alphabet = [
            'a', 'N', 'U', 'L', '.', ' ', ':', '*', QUOTE, '：', DOT, SPACE, TAG, '1', '\u{1}',
            '\u{2401}', 'é',
        ];
        let mut names = vec![String::new()];
        for _ in 0..4 {
            names = names
                .iter()
                .flat_map(|name| {
                    alphabet.iter().map(move |c| {
                        let mut next = name.clone();
                        next.push(*c);
                        next
                    })
                })
                .chain(names.iter().cloned())
                .collect();
        }
        names.sort();
        names.dedup();
        assert!(names.len() > 80_000);
        for remote in names.iter().filter(|n| !n.is_empty()) {
            let local = Platform::Windows.encode(remote).expect("short names fit");
            assert!(windows_accepts(&local), "{remote:?} -> {local:?}");
            assert_eq!(&Platform::Windows.decode(&local), remote, "{local:?}");
        }
    }

    /// Siblings that differ only in case or by the escape all stay distinct.
    #[test]
    fn a_crowded_folder_round_trips() {
        let names = [
            "a", "A", "a.", "A．", "a‛", "con", "CON", "Con.txt", "‛CON", "x:y", "X：Y", "x‛：y",
        ];
        let items: Vec<(String, String)> = names
            .iter()
            .enumerate()
            .map(|(i, n)| (format!("v~{i:02}"), n.to_string()))
            .collect();
        let listing = Listing::new(Platform::Windows, items);
        assert!(listing.omitted().is_empty(), "{:?}", listing.omitted());
        assert_eq!(listing.shown().count(), names.len());
        assert_round_trips(&listing);
    }

    #[test]
    fn tags_are_stable() {
        assert_eq!(with_tag("A.txt", "v~1"), with_tag("A.txt", "v~1"));
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    }
}

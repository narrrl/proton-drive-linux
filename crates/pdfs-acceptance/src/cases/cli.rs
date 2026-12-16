//! What `pdfs` does on Drive itself: copies, sizes and public links.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use serde_json::Value;

use crate::case::{Ctx, skip};
use crate::daemon::Daemon;
use crate::util::{check_bytes, hex_id, now_secs, random_bytes, read, write_durable};

/// The My files mount the case runs in, or None anywhere else.
///
/// `pdfs copy`, `pdfs du` and public links address a path inside My files;
/// synced folders have no path of their own there.
pub fn my_files_root(ctx: &Ctx) -> Option<PathBuf> {
    let daemon = ctx.daemon.as_ref()?;
    let mountpoint = fs::canonicalize(daemon.mountpoint().ok()?).ok()?;
    let root = fs::canonicalize(&ctx.root).ok()?;
    root.starts_with(&mountpoint).then_some(mountpoint)
}

fn require_my_files(ctx: &Ctx) -> Result<std::sync::Arc<Daemon>> {
    let daemon = ctx.require_daemon()?;
    if my_files_root(ctx).is_none() {
        return Err(skip("needs a root inside My files"));
    }
    Ok(daemon)
}

/// `pdfs copy`, returning the name the copy got.
pub fn pdfs_copy(daemon: &Daemon, source: &Path, dest: &Path) -> Result<String> {
    let message = daemon.command(&["copy", &source.to_string_lossy(), &dest.to_string_lossy()])?;
    let message = message.trim();
    match message.strip_prefix("copied to ") {
        Some(name) => Ok(name.to_owned()),
        None => bail!(
            "pdfs copy {}: unexpected reply {message:?}",
            source.display()
        ),
    }
}

/// `pdfs copy` expected to be refused for changes Drive lacks: the refusal,
/// or None if the copy went ahead.
fn pdfs_copy_refused(daemon: &Daemon, source: &Path, dest: &Path) -> Result<Option<String>> {
    match daemon.try_command(&["copy", &source.to_string_lossy(), &dest.to_string_lossy()]) {
        Ok(_) => Ok(None),
        Err(detail) => {
            check!(
                detail.contains("have not reached Proton Drive"),
                "pdfs copy {}: an unexpected refusal: {detail}",
                source.display()
            );
            Ok(Some(detail))
        }
    }
}

/// A small tree worth moving: nesting, an empty file, and a file spanning
/// several content blocks, all with bytes unique to this run.
pub fn move_tree(root: &Path, name: &str) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
    let tag = random_bytes(16);
    let digest = {
        use sha2::Digest;
        sha2::Sha256::digest(&tag)
    };
    let mut large = digest.repeat(330 * 1024 / 32);
    large.extend(random_bytes(4099));
    let mut files = BTreeMap::new();
    files.insert(
        PathBuf::from(name).join("note.txt"),
        [&b"moved note "[..], &tag].concat(),
    );
    files.insert(PathBuf::from(name).join("nested/large.bin"), large);
    files.insert(
        PathBuf::from(name).join("nested/deeper/empty.txt"),
        Vec::new(),
    );
    for (relative, data) in &files {
        let path = root.join(relative);
        sys!(fs::create_dir_all(
            path.parent().expect("a file has a folder")
        ))?;
        write_durable(&path, data)?;
    }
    sys!(fs::create_dir(root.join(name).join("empty-dir")))?;
    Ok(files)
}

fn unchanged_at(root: &Path, files: &BTreeMap<PathBuf, Vec<u8>>, what: &str) -> Result<()> {
    for (relative, data) in files {
        check_bytes(
            &read(&root.join(relative))?,
            data,
            &format!("{} {what}", relative.display()),
        )?;
    }
    Ok(())
}

/// `pdfs copy` makes an exact copy on Drive and uploads nothing.
///
/// A tree and a lone file are copied; the file into its own folder, where its
/// name is taken and the copy gets the next free one. The copy is read back
/// as listed and again after its listing is dropped, and nothing of it may
/// wait in the queue: Drive made it, so there is nothing to send.
pub fn server_copy(ctx: &mut Ctx) -> Result<()> {
    let daemon = require_my_files(ctx)?;
    let root = ctx.root.clone();
    let name = format!("tree-{}", hex_id(8));
    let files = move_tree(&root, &name)?;
    let dest = root.join("copies");
    sys!(fs::create_dir(&dest))?;
    daemon.wait_for_queue()?;

    check!(
        pdfs_copy(&daemon, &root.join(&name), &dest)? == name,
        "the copy of {name} was renamed"
    );
    let note = root.join(&name).join("note.txt");
    let twin = pdfs_copy(&daemon, &note, note.parent().expect("a parent"))?;
    check!(
        twin != "note.txt",
        "the copy of note.txt beside it kept the name {twin:?}"
    );
    check!(
        root.join(&name).join(&twin).is_file(),
        "{twin} is not listed beside note.txt"
    );
    let root_name = root
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let queued: Vec<Value> = daemon
        .queue()?
        .into_iter()
        .filter(|i| {
            let path = i["path"].as_str().unwrap_or("");
            let parts: Vec<&str> = path.split('/').collect();
            parts.contains(&root_name.as_str())
                && (parts.contains(&"copies") || parts.contains(&twin.as_str()))
        })
        .collect();
    check!(
        queued.is_empty(),
        "a server copy queued work: {}",
        super::regressions::describe_uploads(&queued)
    );

    let verify = |when: &str| -> Result<()> {
        for (relative, data) in &files {
            let size = sys!(fs::symlink_metadata(dest.join(relative)))?.len();
            check!(
                size == data.len() as u64,
                "{} {when}: {size} bytes, expected {}",
                relative.display(),
                data.len()
            );
            check_bytes(
                &read(&dest.join(relative))?,
                data,
                &format!("{} {when}", relative.display()),
            )?;
        }
        check!(
            dest.join(&name).join("empty-dir").is_dir(),
            "the empty folder is missing {when}"
        );
        check_bytes(
            &read(&root.join(&name).join(&twin))?,
            &files[&PathBuf::from(&name).join("note.txt")],
            &format!("{twin} {when}"),
        )
    };
    verify("right after the copy")?;
    let mut folders: Vec<PathBuf> = files
        .keys()
        .map(|r| dest.join(r.parent().unwrap_or(Path::new(""))))
        .chain([dest.join(&name), root.join(&name)])
        .collect();
    folders.sort();
    folders.dedup();
    for folder in folders {
        daemon.command(&["refresh", &folder.to_string_lossy()])?;
    }
    verify("after dropping the cached listing")?;
    unchanged_at(&root, &files, "after copying it")
}

/// `pdfs copy` of a file being written is refused, and never copies the
/// version before the last save (B256).
pub fn server_copy_never_copies_an_old_version(ctx: &mut Ctx) -> Result<()> {
    let daemon = require_my_files(ctx)?;
    let path = ctx.path("being-written.txt");
    write_durable(&path, b"first version")?;
    // Its own folder: every case of a run shares the root, and "pdfs copy"
    // already made "copies" there.
    let dest = ctx.path("b256-copies");
    sys!(fs::create_dir(&dest))?;
    daemon.wait_for_queue()?;
    {
        let file = sys!(crate::sys::open(&path, libc::O_WRONLY | libc::O_TRUNC, 0))?;
        sys!(crate::util::pwrite_all(
            &file,
            b"second version, still open",
            0
        ))?;
        check!(
            pdfs_copy_refused(&daemon, &path, &dest)?.is_some(),
            "pdfs copy went ahead while the file had unsaved writes"
        );
        check!(
            !dest.join("being-written.txt").exists(),
            "a refused copy left a file behind"
        );
    }
    // Right after the close: refused while the upload is owed, then the new
    // bytes. Never the first version.
    let saved = b"third version, saved";
    write_durable(&path, saved)?;
    let deadline = Instant::now() + daemon.timeout;
    let mut refusals = 0;
    while pdfs_copy_refused(&daemon, &path, &dest)?.is_some() {
        refusals += 1;
        check!(
            Instant::now() < deadline,
            "pdfs copy was still refused after {:?}",
            daemon.timeout
        );
        std::thread::sleep(Duration::from_secs(1));
    }
    ctx.note("refusals before the upload landed", refusals);
    check_bytes(
        &read(&dest.join("being-written.txt"))?,
        saved,
        "the copy made right after a save",
    )
}

/// `pdfs du` counts exactly what is below a folder, trash included.
pub fn folder_size(ctx: &mut Ctx) -> Result<()> {
    let daemon = require_my_files(ctx)?;
    let name = format!("sized-{}", hex_id(8));
    let files = move_tree(&ctx.root, &name)?;
    let folder = ctx.path(&name);
    let items = count_below(&folder)?;
    daemon.wait_for_queue()?;
    let size = || daemon.json(&["du", &folder.to_string_lossy()]);
    // Drive may add a new tree up a moment after it lands.
    let deadline = Instant::now() + daemon.timeout;
    let mut answer = size()?;
    while answer["items"].as_u64() != Some(items) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_secs(2));
        answer = size()?;
    }
    check!(
        answer["items"].as_u64() == Some(items),
        "pdfs du counts {} items, expected {items}",
        answer["items"]
    );
    let total: usize = files.values().map(Vec::len).sum();
    let bytes = answer["size"].as_u64().unwrap_or(0);
    check!(
        bytes >= total as u64,
        "pdfs du reports {bytes} bytes for {total} bytes of files"
    );
    ctx.info(format!(
        "{bytes} bytes on Drive for {total} bytes in {items} items"
    ));
    sys!(fs::remove_file(folder.join("note.txt")))?;
    daemon.wait_for_queue()?;
    check!(
        size()?["items"].as_u64() == Some(items),
        "a file moved to the trash stopped counting in pdfs du"
    );
    Ok(())
}

fn count_below(dir: &Path) -> Result<u64> {
    let mut count = 0;
    for entry in sys!(fs::read_dir(dir))? {
        let entry = sys!(entry)?;
        count += 1;
        if sys!(entry.file_type())?.is_dir() {
            count += count_below(&entry.path())?;
        }
    }
    Ok(count)
}

fn public_link(daemon: &Daemon, path: &Path) -> Result<Value> {
    Ok(daemon.json(&["members", &path.to_string_lossy()])?["link"].clone())
}

/// The part of a public link's URL that names the link, without the
/// password fragment.
fn link_token(url: &Value) -> Result<String> {
    let Some(url) = url.as_str().filter(|u| !u.is_empty()) else {
        bail!("the link has no URL")
    };
    Ok(url.split('#').next().unwrap_or(url).to_owned())
}

/// `pdfs public-link update` changes a link and keeps its URL.
///
/// Each option changed alone leaves the others as they were: a role change
/// keeps the password, removing the password keeps the expiry. A link id
/// that is not the folder's link is refused.
pub fn public_link_update(ctx: &mut Ctx) -> Result<()> {
    let daemon = require_my_files(ctx)?;
    let folder = ctx.path("linked");
    sys!(fs::create_dir(&folder))?;
    write_durable(&folder.join("inside.txt"), b"behind a public link")?;
    daemon.wait_for_queue()?;
    let folder_arg = folder.to_string_lossy().into_owned();
    let password = format!("pw-{}", hex_id(12));
    let created = daemon.json(&[
        "public-link",
        "create",
        &folder_arg,
        "--password",
        &password,
    ])?["link"]
        .clone();
    let link_id = created["id"].as_str().unwrap_or("").to_owned();
    let token = link_token(&created["url"])?;
    let result = (|| -> Result<()> {
        check!(
            created["has_password"].as_bool() == Some(true),
            "the new link has no password"
        );
        let update = |args: &[&str]| -> Result<Value> {
            // Options first: a link id may start with "-", so the
            // positional arguments follow "--".
            let mut all = vec!["public-link", "update"];
            all.extend_from_slice(args);
            all.extend(["--", folder_arg.as_str(), link_id.as_str()]);
            let link = daemon.json(&all)?["link"].clone();
            check!(
                link["id"].as_str() == Some(link_id.as_str()),
                "the update replaced the link: {} for {link_id}",
                link["id"]
            );
            if !link["url"].is_null() {
                check!(
                    link_token(&link["url"])? == token,
                    "the update changed the link's URL"
                );
            }
            let listed = public_link(&daemon, &folder)?;
            check!(
                listed["id"].as_str() == Some(link_id.as_str()),
                "the link is gone after the update: {listed}"
            );
            Ok(listed)
        };
        let listed = update(&["--role", "editor"])?;
        check!(
            listed["role"] == "editor",
            "the role is {} after changing it to editor",
            listed["role"]
        );
        check!(
            listed["has_password"].as_bool() == Some(true),
            "changing the role removed the password"
        );

        let expires = now_secs() + 7 * 24 * 3600;
        let listed = update(&["--no-password", "--expires", &expires.to_string()])?;
        check!(
            listed["has_password"].as_bool() == Some(false),
            "--no-password kept the password"
        );
        check!(
            listed["expires"].as_u64() == Some(expires),
            "the expiry is {}, expected {expires}",
            listed["expires"]
        );
        check!(
            listed["role"] == "editor",
            "removing the password changed the role"
        );

        let listed = update(&["--no-expiry"])?;
        check!(
            listed["expires"].is_null(),
            "--no-expiry kept the expiry {}",
            listed["expires"]
        );

        let wrong = format!("not-{link_id}");
        match daemon.try_command(&[
            "public-link",
            "update",
            "--role",
            "viewer",
            "--",
            &folder_arg,
            &wrong,
        ]) {
            Err(message) => check!(
                message.contains("not found"),
                "a wrong link id was refused for another reason: {message}"
            ),
            Ok(_) => bail!("an update with a wrong link id went ahead"),
        }
        check!(
            public_link(&daemon, &folder)?["role"] == "editor",
            "a refused update changed the link"
        );
        Ok(())
    })();
    let _ = daemon.try_command(&["public-link", "remove", "--", &folder_arg, &link_id]);
    result
}

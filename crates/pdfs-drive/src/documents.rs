//! Proton Docs documents and sheets, as files a computer can open.
//!
//! A document has no file content and, on Drive, no extension. It exists only at
//! docs.proton.me, its revision has no blocks, and its listed size belongs to
//! nothing that can be read. So every read of one failed with `EIO`, and no
//! program could be found for it. [`Documents`] gives each what it lacks, here
//! only:
//!
//! - a name ending in `.protondoc` or `.protonsheet`, as Proton's own Windows and
//!   Mac clients have it. File managers go by the name alone on a network mount,
//!   so nothing in the content could take its place. The extension is taken off
//!   again in every name sent to Drive, so nothing there is renamed.
//! - content: a desktop entry of type `Link` with its address, which `pdfs
//!   open-document` opens in the browser. It is built from the node alone, so it
//!   needs no download and is the same every time.
//!
//! The link is never sent to Drive. [`is_document`] is what the tree refuses
//! writes by, and [`Documents`] refuses a revision that gets past it.

use std::io::{Read, Write};
use std::sync::Arc;

use async_trait::async_trait;
use futures::TryStreamExt as _;
use proton_drive_rs::proton_sdk::account::Quota;
use proton_drive_rs::proton_sdk::error::{ProtonError, Result};
use proton_drive_rs::proton_sdk::ids::{DriveEventId, NodeUid, ShareId};
use proton_drive_rs::{
    AvailableNameTarget, Device, DeviceType, DriveEvent, DriveEventScopeId, Node, NodeKind,
    NodeMoveItem, Thumbnail, ThumbnailType, TrashedNode,
};
use sha1::{Digest, Sha1};

use crate::{
    DriveApi, NodeOutcomes, OutcomeStream, RevisionRead, RevisionUpload, SealedUpload,
    digest::hex_lower,
};

/// What the media type of every document starts with.
pub const MEDIA_TYPES: &str = "application/vnd.proton.";

/// What docs.proton.me calls a document of `media_type`, as Proton's own SDK has
/// it; `None` for an ordinary file.
fn kind_of(media_type: &str) -> Option<&'static str> {
    match media_type {
        "application/vnd.proton.doc" => Some("doc"),
        "application/vnd.proton.sheet" => Some("sheet"),
        _ => None,
    }
}

fn extension(kind: &str) -> &'static str {
    match kind {
        "sheet" => ".protonsheet",
        _ => ".protondoc",
    }
}

/// `name` without a document's extension, with the extension; `None` when it has
/// none or is nothing else.
fn split_extension(name: &str) -> Option<(&str, &'static str)> {
    ["doc", "sheet"].into_iter().map(extension).find_map(|ext| {
        let stem = name.strip_suffix(ext)?;
        (!stem.is_empty()).then_some((stem, ext))
    })
}

fn document_kind(node: &Node) -> Option<&'static str> {
    match &node.kind {
        NodeKind::File { media_type, .. } => kind_of(media_type),
        NodeKind::Folder => None,
    }
}

/// Whether `node` is a Proton Docs document or sheet, which can be edited only
/// in the browser.
pub fn is_document(node: &Node) -> bool {
    document_kind(node).is_some()
}

/// Percent-encode everything but the characters of an id, so nothing the server
/// sends can end the address or start another line.
fn encode(id: &str) -> String {
    id.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn link(uid: &NodeUid, kind: &str) -> Vec<u8> {
    let icon = match kind {
        "sheet" => "x-office-spreadsheet",
        _ => "x-office-document",
    };
    format!(
        "[Desktop Entry]\nType=Link\nName=Proton Docs\nIcon={icon}\n\
         URL=https://docs.proton.me/doc?type={kind}&mode=open&volumeId={}&linkId={}\n",
        encode(uid.volume_id.as_str()),
        encode(uid.link_id.as_str()),
    )
    .into_bytes()
}

/// Where a document's `link` leads, or `None` when it is not the link of one. A
/// file from anywhere can have the extension, so only docs.proton.me will do.
pub fn address(link: &str) -> Option<&str> {
    link.lines()
        .filter_map(|line| line.strip_prefix("URL="))
        .find(|url| {
            url.starts_with("https://docs.proton.me/doc?")
                && url.bytes().all(|byte| byte.is_ascii_graphic())
        })
}

/// Give a document its extension, and the size and digest of its link. Any other
/// node is unchanged, and so is one presented before.
pub fn present(mut node: Node) -> Node {
    if let Some(kind) = document_kind(&node) {
        let ext = extension(kind);
        // A name that would become too long for a file here is better kept.
        if !node.name.ends_with(ext) && node.name.len() + ext.len() <= 255 {
            node.name.push_str(ext);
        }
        let link = link(&node.uid, kind);
        if let NodeKind::File {
            claimed_size,
            content_sha1,
            ..
        } = &mut node.kind
        {
            *claimed_size = Some(link.len() as i64);
            *content_sha1 = Some(hex_lower(&Sha1::digest(&link)));
        }
    }
    node
}

struct Link {
    bytes: Vec<u8>,
    blocks: [u64; 1],
}

#[async_trait]
impl RevisionRead for Link {
    fn size(&self) -> u64 {
        self.blocks[0]
    }

    fn block_sizes(&self) -> &[u64] {
        &self.blocks
    }

    async fn read_at(&self, offset: u64, length: u64) -> Result<Vec<u8>> {
        let len = self.blocks[0];
        let start = offset.min(len) as usize;
        let end = offset.saturating_add(length).min(len) as usize;
        Ok(self.bytes[start..end].to_vec())
    }
}

/// Tells whether a download wrote anything.
struct Tracked<'a> {
    inner: &'a mut (dyn Write + Send),
    wrote: bool,
}

impl Write for Tracked<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.wrote |= !bytes.is_empty();
        self.inner.write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// A [`DriveApi`] that forwards to `inner` and serves documents as links.
pub struct Documents {
    inner: Arc<dyn DriveApi>,
}

impl Documents {
    pub fn new(inner: Arc<dyn DriveApi>) -> Self {
        Self { inner }
    }

    /// The link of `uid`, or `None` when it is not a document. Asked only about a
    /// revision that turned out to have no content, so reading an ordinary file
    /// costs nothing extra.
    async fn link_of(&self, uid: &NodeUid) -> Result<Option<Vec<u8>>> {
        let node = self.inner.get_node(uid).await?;
        Ok(node.and_then(|node| document_kind(&node).map(|kind| link(uid, kind))))
    }

    /// The name Drive has for `uid` when it is called `name` here.
    async fn remote_name(&self, uid: &NodeUid, name: &str) -> Result<String> {
        if let Some((stem, ext)) = split_extension(name)
            && let Some(node) = self.inner.get_node(uid).await?
            && document_kind(&node).is_some_and(|kind| extension(kind) == ext)
        {
            return Ok(stem.to_owned());
        }
        Ok(name.to_owned())
    }

    async fn write_link(&self, uid: &NodeUid, output: &mut (dyn Write + Send)) -> Result<()> {
        if let Some(link) = self.link_of(uid).await? {
            output.write_all(&link).map_err(|error| {
                ProtonError::invalid_operation(format!("write document link: {error}"))
            })?;
        }
        Ok(())
    }

    /// Refuse to replace a document with file content, which would destroy it.
    ///
    /// The mount never gets here, since the tree refuses the write. A synced
    /// folder can: its files are ordinary local ones. It costs one request per
    /// replaced file, in the background.
    async fn refuse_document(&self, uid: &NodeUid) -> Result<()> {
        match self.inner.get_node(uid).await? {
            Some(node) if is_document(&node) => Err(ProtonError::invalid_operation(
                "this is a Proton Docs document; edit it in the browser",
            )),
            _ => Ok(()),
        }
    }
}

#[async_trait]
impl DriveApi for Documents {
    async fn get_my_files_folder(&self) -> Result<Node> {
        self.inner.get_my_files_folder().await
    }

    async fn context_share_id(&self, uid: &NodeUid) -> Result<ShareId> {
        self.inner.context_share_id(uid).await
    }

    async fn get_node(&self, uid: &NodeUid) -> Result<Option<Node>> {
        Ok(self.inner.get_node(uid).await?.map(present))
    }

    async fn enumerate_nodes(&self, uids: &[NodeUid]) -> Result<Vec<Node>> {
        Ok(self
            .inner
            .enumerate_nodes(uids)
            .await?
            .into_iter()
            .map(present)
            .collect())
    }

    async fn enumerate_nodes_light(&self, uids: &[NodeUid]) -> Result<Vec<Node>> {
        Ok(self
            .inner
            .enumerate_nodes_light(uids)
            .await?
            .into_iter()
            .map(present)
            .collect())
    }

    async fn enumerate_folder_children_node_uids(
        &self,
        folder_uid: &NodeUid,
    ) -> Result<Vec<NodeUid>> {
        self.inner
            .enumerate_folder_children_node_uids(folder_uid)
            .await
    }

    async fn enumerate_events(
        &self,
        scope: &DriveEventScopeId,
        cursor: Option<&DriveEventId>,
    ) -> Result<Vec<DriveEvent>> {
        self.inner.enumerate_events(scope, cursor).await
    }

    async fn invalidate_caches_for_event(&self, event: &DriveEvent) -> Result<()> {
        self.inner.invalidate_caches_for_event(event).await
    }

    async fn create_folder(
        &self,
        parent_uid: &NodeUid,
        name: &str,
        last_modification_time: Option<i64>,
    ) -> Result<NodeUid> {
        self.inner
            .create_folder(parent_uid, name, last_modification_time)
            .await
    }

    async fn upload_file(
        &self,
        parent_uid: &NodeUid,
        name: &str,
        media_type: &str,
        contents: &[u8],
    ) -> Result<NodeUid> {
        self.inner
            .upload_file(parent_uid, name, media_type, contents)
            .await
    }

    async fn upload_file_from_dyn(
        &self,
        parent_uid: &NodeUid,
        name: &str,
        media_type: &str,
        reader: &mut (dyn Read + Send),
        intended_size: i64,
        thumbnails: Vec<Thumbnail>,
        last_modification_time: Option<i64>,
        aead: bool,
    ) -> Result<NodeUid> {
        self.inner
            .upload_file_from_dyn(
                parent_uid,
                name,
                media_type,
                reader,
                intended_size,
                thumbnails,
                last_modification_time,
                aead,
            )
            .await
    }

    async fn upload_file_replacing_draft_from_dyn(
        &self,
        parent_uid: &NodeUid,
        name: &str,
        media_type: &str,
        reader: &mut (dyn Read + Send),
        intended_size: i64,
        thumbnails: Vec<Thumbnail>,
        last_modification_time: Option<i64>,
        aead: bool,
    ) -> Result<NodeUid> {
        self.inner
            .upload_file_replacing_draft_from_dyn(
                parent_uid,
                name,
                media_type,
                reader,
                intended_size,
                thumbnails,
                last_modification_time,
                aead,
            )
            .await
    }

    async fn upload_new_revision_from_dyn(
        &self,
        file_uid: &NodeUid,
        reader: &mut (dyn Read + Send),
        intended_size: i64,
        thumbnails: Vec<Thumbnail>,
        last_modification_time: Option<i64>,
    ) -> Result<SealedUpload> {
        self.refuse_document(file_uid).await?;
        self.inner
            .upload_new_revision_from_dyn(
                file_uid,
                reader,
                intended_size,
                thumbnails,
                last_modification_time,
            )
            .await
    }

    async fn upload_new_revision_over_dyn(
        &self,
        file_uid: &NodeUid,
        expected: &str,
        reader: &mut (dyn Read + Send),
        intended_size: i64,
        thumbnails: Vec<Thumbnail>,
        last_modification_time: Option<i64>,
    ) -> Result<RevisionUpload> {
        self.refuse_document(file_uid).await?;
        self.inner
            .upload_new_revision_over_dyn(
                file_uid,
                expected,
                reader,
                intended_size,
                thumbnails,
                last_modification_time,
            )
            .await
    }

    async fn open_revision(&self, uid: &NodeUid) -> Result<Arc<dyn RevisionRead>> {
        let revision = self.inner.open_revision(uid).await?;
        if revision.size() == 0
            && let Some(bytes) = self.link_of(uid).await?
        {
            return Ok(Arc::new(Link {
                blocks: [bytes.len() as u64],
                bytes,
            }));
        }
        Ok(revision)
    }

    async fn download_thumbnail(
        &self,
        uid: &NodeUid,
        thumbnail_type: ThumbnailType,
    ) -> Result<Option<Vec<u8>>> {
        self.inner.download_thumbnail(uid, thumbnail_type).await
    }

    async fn download_file_to_dyn(
        &self,
        uid: &NodeUid,
        output: &mut (dyn Write + Send),
    ) -> Result<()> {
        let mut tracked = Tracked {
            inner: &mut *output,
            wrote: false,
        };
        self.inner.download_file_to_dyn(uid, &mut tracked).await?;
        if tracked.wrote {
            return Ok(());
        }
        self.write_link(uid, output).await
    }

    async fn download_revision_to_dyn(
        &self,
        file_uid: &NodeUid,
        revision_id: &str,
        writer: &mut (dyn Write + Send),
    ) -> Result<()> {
        let mut tracked = Tracked {
            inner: &mut *writer,
            wrote: false,
        };
        self.inner
            .download_revision_to_dyn(file_uid, revision_id, &mut tracked)
            .await?;
        if tracked.wrote {
            return Ok(());
        }
        self.write_link(file_uid, writer).await
    }

    async fn rename_node(
        &self,
        uid: &NodeUid,
        new_name: &str,
        new_media_type: Option<&str>,
    ) -> Result<()> {
        let name = self.remote_name(uid, new_name).await?;
        self.inner.rename_node(uid, &name, new_media_type).await
    }

    async fn move_node(&self, uid: &NodeUid, new_parent: &NodeUid) -> Result<()> {
        self.inner.move_node(uid, new_parent).await
    }

    async fn copy_node(
        &self,
        uid: &NodeUid,
        new_parent: &NodeUid,
        name: Option<&str>,
    ) -> Result<NodeUid> {
        let name = match name {
            Some(name) => Some(self.remote_name(uid, name).await?),
            None => None,
        };
        self.inner.copy_node(uid, new_parent, name.as_deref()).await
    }

    async fn get_available_name(
        &self,
        parent_uid: &NodeUid,
        name: &str,
        target: AvailableNameTarget,
    ) -> Result<String> {
        // Nothing tells a document's name from that of an ordinary file with the
        // extension, so the answer is free for both.
        let Some((stem, ext)) = split_extension(name) else {
            return self
                .inner
                .get_available_name(parent_uid, name, target)
                .await;
        };
        let stem = self
            .inner
            .get_available_name(parent_uid, stem, target)
            .await?;
        self.inner
            .get_available_name(parent_uid, &format!("{stem}{ext}"), target)
            .await
    }

    fn move_nodes_streaming<'a>(
        &'a self,
        items: Vec<NodeMoveItem>,
        new_parent: NodeUid,
    ) -> OutcomeStream<'a> {
        let named = |item: &NodeMoveItem| {
            item.target_name
                .as_deref()
                .is_some_and(|name| split_extension(name).is_some())
        };
        if !items.iter().any(named) {
            return self.inner.move_nodes_streaming(items, new_parent);
        }
        Box::pin(
            futures::stream::once(async move {
                let mut items = items;
                for item in &mut items {
                    if let Some(name) = &item.target_name {
                        item.target_name = Some(self.remote_name(&item.uid, name).await?);
                    }
                }
                Ok::<_, ProtonError>(self.inner.move_nodes_streaming(items, new_parent))
            })
            .try_flatten(),
        )
    }

    async fn trash_nodes(&self, uids: &[NodeUid]) -> Result<NodeOutcomes> {
        self.inner.trash_nodes(uids).await
    }

    async fn restore_nodes(&self, uids: &[NodeUid]) -> Result<NodeOutcomes> {
        self.inner.restore_nodes(uids).await
    }

    fn restore_nodes_streaming<'a>(&'a self, uids: &[NodeUid]) -> OutcomeStream<'a> {
        self.inner.restore_nodes_streaming(uids)
    }

    fn delete_nodes_streaming<'a>(&'a self, uids: &[NodeUid]) -> OutcomeStream<'a> {
        self.inner.delete_nodes_streaming(uids)
    }

    async fn enumerate_trash_node_uids(&self) -> Result<Vec<NodeUid>> {
        self.inner.enumerate_trash_node_uids().await
    }

    async fn empty_trash(&self) -> Result<()> {
        self.inner.empty_trash().await
    }

    async fn enumerate_trashed_nodes_light(&self, uids: &[NodeUid]) -> Result<Vec<TrashedNode>> {
        Ok(self
            .inner
            .enumerate_trashed_nodes_light(uids)
            .await?
            .into_iter()
            .map(|trashed| TrashedNode {
                node: present(trashed.node),
                ..trashed
            })
            .collect())
    }

    async fn quota(&self) -> Result<Quota> {
        self.inner.quota().await
    }

    async fn enumerate_devices(&self) -> Result<Vec<Device>> {
        self.inner.enumerate_devices().await
    }

    async fn create_device(&self, name: &str, device_type: DeviceType) -> Result<Device> {
        self.inner.create_device(name, device_type).await
    }

    fn landing(&self, uid: &NodeUid) {
        self.inner.landing(uid);
    }

    fn listed(&self, folder: &NodeUid) {
        self.inner.listed(folder);
    }
}

#[cfg(all(test, feature = "sim"))]
mod tests {
    use super::*;
    use crate::sim::fake_drive::{FakeDrive, Faults};

    const DOC: &str = "application/vnd.proton.doc";

    async fn drive_with(media_type: &str, content: &[u8]) -> (Arc<dyn DriveApi>, NodeUid) {
        let drive = FakeDrive::new();
        let client = drive.client(1, Faults::none());
        let uid = client
            .upload_file(&drive.root(), "notes", media_type, content)
            .await
            .unwrap();
        (Arc::new(Documents::new(Arc::new(client))), uid)
    }

    #[test]
    fn the_link_leads_to_the_document_and_escapes_its_ids() {
        let uid = NodeUid::new("vol-_1".into(), "a\nExec=b".into());
        assert_eq!(
            String::from_utf8(link(&uid, "sheet")).unwrap(),
            "[Desktop Entry]\nType=Link\nName=Proton Docs\nIcon=x-office-spreadsheet\n\
             URL=https://docs.proton.me/doc?type=sheet&mode=open&volumeId=vol-_1&linkId=a%0AExec%3Db\n"
        );
    }

    #[tokio::test]
    async fn a_document_reads_as_its_link_by_every_route() {
        let (drive, uid) = drive_with(DOC, b"").await;
        let expected = link(&uid, "doc");
        for node in [
            drive.get_node(&uid).await.unwrap().unwrap(),
            drive
                .enumerate_nodes(std::slice::from_ref(&uid))
                .await
                .unwrap()
                .remove(0),
            drive
                .enumerate_nodes_light(std::slice::from_ref(&uid))
                .await
                .unwrap()
                .remove(0),
        ] {
            assert!(is_document(&node));
            assert_eq!(crate::node_size(&node), expected.len() as u64);
        }
        let revision = drive.open_revision(&uid).await.unwrap();
        assert_eq!(revision.size(), expected.len() as u64);
        assert_eq!(revision.read_at(0, 1 << 20).await.unwrap(), expected);
        assert_eq!(revision.read_at(5, 4).await.unwrap(), expected[5..9]);
        assert!(revision.read_at(1 << 20, 4).await.unwrap().is_empty());
        let mut out = Vec::new();
        drive.download_file_to(&uid, &mut out).await.unwrap();
        assert_eq!(out, expected);
    }

    #[test]
    fn only_a_link_to_a_document_has_an_address() {
        let uid = NodeUid::new("vol".into(), "link".into());
        let text = String::from_utf8(link(&uid, "doc")).unwrap();
        assert_eq!(
            address(&text),
            Some("https://docs.proton.me/doc?type=doc&mode=open&volumeId=vol&linkId=link")
        );
        for other in [
            "URL=https://docs.proton.me.evil.example/doc?type=doc",
            "URL=https://evil.example/https://docs.proton.me/doc?",
            "URL=file:///etc/passwd",
            "URL=https://docs.proton.me/doc?a b",
            "Exec=https://docs.proton.me/doc?type=doc",
            "",
        ] {
            assert_eq!(address(other), None, "{other}");
        }
    }

    #[tokio::test]
    async fn the_extension_is_only_here() {
        let fake = FakeDrive::new();
        let client = fake.client(1, Faults::none());
        let root = fake.root();
        let uid = client.upload_file(&root, "notes", DOC, b"").await.unwrap();
        let plain = client
            .upload_file(&root, "a.protondoc", "text/plain", b"")
            .await
            .unwrap();
        let drive = Documents::new(Arc::new(client));

        let node = drive.get_node(&uid).await.unwrap().unwrap();
        assert_eq!(node.name, "notes.protondoc");
        assert_eq!(present(node.clone()).name, "notes.protondoc");
        drive
            .rename_node(&uid, "plan.protondoc", None)
            .await
            .unwrap();
        assert_eq!(fake.lookup("plan"), Some(uid.clone()));
        // Drive refuses the next change until the rename is known, as for any file.
        let renamed = DriveEvent::NodeUpdated {
            id: DriveEventId::from("renamed"),
            node_uid: uid.clone(),
            parent_node_uid: None,
            is_trashed: false,
            is_shared: false,
        };
        drive.invalidate_caches_for_event(&renamed).await.unwrap();

        let folder = drive.create_folder(&root, "sub", None).await.unwrap();
        let item = NodeMoveItem {
            uid: uid.clone(),
            target_name: Some("moved.protondoc".into()),
        };
        let landed: Vec<_> = drive
            .move_nodes_streaming(vec![item], folder.clone())
            .try_collect()
            .await
            .unwrap();
        assert!(landed[0].1.is_ok(), "{:?}", landed[0].1);
        assert_eq!(fake.lookup("sub/moved"), Some(uid.clone()));

        let free = drive
            .get_available_name(&folder, "moved.protondoc", AvailableNameTarget::File)
            .await
            .unwrap();
        assert_eq!(free, "moved (1).protondoc");
        drive.copy_node(&uid, &folder, Some(&free)).await.unwrap();
        assert!(fake.lookup("sub/moved (1)").is_some());

        // An ordinary file keeps the extension it has.
        drive
            .rename_node(&plain, "b.protondoc", None)
            .await
            .unwrap();
        assert_eq!(fake.lookup("b.protondoc"), Some(plain));
    }

    #[tokio::test]
    async fn a_document_refuses_file_content() {
        let (drive, uid) = drive_with(DOC, b"").await;
        let sent = drive
            .upload_new_revision_from(&uid, &b"x"[..], 1, Vec::new(), None)
            .await;
        assert!(
            sent.unwrap_err()
                .to_string()
                .contains("edit it in the browser")
        );
    }

    #[tokio::test]
    async fn ordinary_files_are_unchanged() {
        for content in [&b""[..], b"hello"] {
            let (drive, uid) = drive_with("text/plain", content).await;
            let mut out = Vec::new();
            drive.download_file_to(&uid, &mut out).await.unwrap();
            assert_eq!(out, content);
            drive
                .upload_new_revision_from(&uid, &b"new"[..], 3, Vec::new(), None)
                .await
                .unwrap();
        }
    }
}

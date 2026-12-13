//! Inode numbers the tree reserves, and the volume of nodes that only exist
//! here.

use pdfs_store::db::LOCAL_VOLUME;
use proton_drive_rs::proton_sdk::ids::{LinkId, NodeUid, VolumeId};

/// The root inode of every session. Each session calls its own root 1.
pub const ROOT_INO: u64 = 1;

/// Parent inode for a persisted node whose parent row is missing from the
/// database. No folder carries this inode, so such a node is listed by nobody
/// and stays inert until a live enumeration re-parents it.
pub const ORPHAN_INO: u64 = 0;

/// The volume id of the folders this client makes up, such as "Shared with
/// me". No such volume exists on Drive.
pub const VIRTUAL_VOLUME: &str = "virtual";

/// Whether `uid` names a folder this client made up rather than a Drive node.
pub fn is_virtual_uid(uid: &NodeUid) -> bool {
    uid.volume_id.as_str() == VIRTUAL_VOLUME
}

/// Whether this node exists only on this machine, so far. Such a uid is
/// meaningless to the API and must never be sent to it.
pub fn is_local_uid(uid: &NodeUid) -> bool {
    uid.volume_id.as_str() == LOCAL_VOLUME
}

/// The uid a node made on this machine goes by until it lands, so it can be
/// interned, listed and written to before the server has ever heard of it:
/// its row's local id, as [`pdfs_store::db::local_uid`] has it.
pub fn local_node_uid(lid: i64) -> NodeUid {
    NodeUid::new(VolumeId::from(LOCAL_VOLUME), LinkId::from(lid.to_string()))
}

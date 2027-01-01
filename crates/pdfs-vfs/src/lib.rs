//! The mounted-files service: what a file open through a mount is, and what
//! happens to its bytes between `open` and `close`.
//!
//! Step 5 of the 4.0 plan in `docs/development/services.md` moves the mount's
//! state here, slice by slice, so that it can be built and tested without a
//! kernel. Nothing in this crate knows about `fuser` or errno: the FUSE
//! adapter in `pdfs-fuse` maps the typed errors at the boundary.
//!
//! So far it holds the tree ([`tree`]): the nodes a mount shows, their
//! stable inode numbers, and the per-mount roots; and the open files
//! ([`open`]): the scratch file a handle writes into, which bytes of it are
//! authored, the released write that waits for its upload, and directory
//! handles; what the mount accepted but has not sent to Drive yet
//! ([`writes`]); the POSIX rules on names and on what a rename may replace,
//! and the local name of a Drive item on Linux and on Windows
//! ([`names`]); which nodes a folder lists ([`nodes`]); and four services
//! behind host ports: the open files from open to close ([`files`]);
//! create, mkdir, unlink, rmdir and rename ([`namespace`]); the read path,
//! bytes of one revision from the caches or from Drive ([`reads`]); and a
//! folder's listing from Drive, with exact file sizes ([`listings`]). What
//! changed on Drive since a stored cursor comes as facts ([`changes`]).
//! Drive's trash ([`trash`]), a file's earlier versions ([`revisions`]), sharing
//! ([`sharing`]) and search ([`search`]) are services of the same kind, so a
//! daemon without FUSE can offer them too.
//!
//! A second adapter, [`headless`], serves the same services by path with no
//! kernel and no Drive. The scenarios in `conformance` (with the
//! `test-support` feature) run through it here and through a FUSE mount in
//! `pdfs-fuse`, and both have to see the same outcomes.

pub mod changes;
#[cfg(any(test, feature = "test-support"))]
pub mod conformance;
pub mod drain;
pub mod files;
pub mod headless;
pub mod ids;
pub mod listings;
pub mod names;
pub mod namespace;
pub mod nodes;
pub mod open;
pub mod pio;
pub mod reads;
pub mod revisions;
pub mod search;
pub mod sharing;
pub mod standalone;
pub mod trash;
pub mod tree;
pub mod writes;

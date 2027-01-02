//! Every case, in the order a target runs them.

pub mod cli;
pub mod computers;
pub mod contract;
pub mod faults;
pub mod moves;
pub mod perf;
pub mod photos;
pub mod recovery;
pub mod regressions;
pub mod replays;
pub mod shares;
pub mod workloads;

use crate::case::{Case, Tag};

/// The cases every target runs: the contract first, then the regressions,
/// then what `pdfs` does on Drive, and the restart drill last.
pub fn contract_cases() -> Vec<Case> {
    use contract as c;
    use regressions as r;
    use workloads as w;
    let mut cases = vec![
        Case::new("creation and open flags", c::create_flags),
        Case::new("positioned and vectored I/O", c::positioned_and_vectored_io),
        Case::new(
            "truncate, growth, sparse ranges, and EOF",
            c::resize_and_sparse_io,
        ),
        Case::new("mmap and zero-copy copy paths", c::mmap_and_copy_paths),
        Case::new(
            "copy_file_range across calls, at offsets, and from an open file",
            c::copy_file_range_ranges,
        ),
        Case::new(
            "namespace operations and POSIX errors",
            c::namespace_and_errors,
        ),
        Case::new(
            "open-handle lifetime across unlink and rename",
            c::open_lifetime,
        ),
        Case::new(
            "names, lookup, stat, and enumeration",
            c::names_and_enumeration,
        ),
        Case::new(
            "readdir stability under concurrent mutation",
            c::readdir_stability,
        ),
        Case::new(
            "metadata updates and path-based truncate",
            c::metadata_updates,
        ),
        Case::new(
            "extended attributes and the thumbnail interface",
            c::extended_attributes,
        ),
        Case::new(
            "allocation, punched holes, and hole-seeking",
            c::allocation_and_holes,
        ),
        Case::new(
            "unsupported operations refuse cleanly",
            w::unsupported_operations,
        ),
        Case::new("independent and shared-file concurrency", w::concurrency),
        // Each change and each first read is a network round trip on a mount,
        // and these make many.
        Case::new(
            "application workloads (editor, tar, sqlite, git, rsync)",
            w::application_workloads,
        )
        .scale(2),
        Case::new(
            "block boundaries and overwrites that change the block count",
            w::block_boundaries_and_overwrites,
        ),
        Case::new("unusual but legal names", w::unusual_names_case).scale(2),
        Case::new("a deep tree", w::deep_tree),
        Case::new("a wide directory", w::wide_directory).scale(2),
        Case::new(
            "rename patterns: swap, chain, rotation, replace under a reader",
            w::rename_patterns,
        ),
        Case::new(
            "coherency between handles and across reopen",
            w::handle_coherency,
        ),
        Case::new("throughput floors", w::throughput).tag(Tag::Perf),
        Case::new(
            "regression B7: renamed directory stays traversable",
            r::b7_renamed_directory,
        )
        .tag(Tag::Regression),
        Case::new(
            "regression B69: identical rewrite makes no conflict",
            r::b69_identical_rewrite,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B70: transient download name is not sealed",
            r::b70_transient_download_name,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B74: rename after close keeps its content",
            r::b74_rename_after_close,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B34: a viewer share is read-only and queues nothing",
            r::b34_viewer_share_is_read_only,
        )
        .live()
        .tag(Tag::Share),
        Case::new(
            "regression B34b: an editor share still writes",
            r::b34b_editor_share_still_writes,
        )
        .live()
        .tag(Tag::Share),
        Case::new(
            "synthetic Shared-with-me directory contract",
            r::shared_directory_contract,
        )
        .live()
        .tag(Tag::Share),
        Case::new(
            "regression B79: an on-demand device folder accepts writes",
            r::b79_ondemand_location_accepts_writes,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B100: a copied tree reads back at its exact sizes",
            r::b100_copied_tree_exact_sizes,
        )
        .tag(Tag::Regression),
        Case::new(
            "regression B101: a write during its create's upload reaches Drive",
            r::b101_write_during_create_upload,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B113: moving a file before its upload makes no conflict",
            r::b113_move_before_upload,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B102: removing a folder drops the uploads queued inside it",
            r::b102_removed_folder_takes_its_uploads,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B94: a deleted .part file leaves nothing queued",
            r::b94_deleted_transient_file,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B95: a .tmp file uploads at once",
            r::b95_tmp_name_uploads,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B111: renaming a file straight back works",
            r::b111_rename_back_at_once,
        )
        .tag(Tag::Regression),
        Case::new(
            "regression B121: a file renamed and moved at once lands",
            r::b121_move_right_after_rename,
        )
        .tag(Tag::Regression),
        Case::new(
            "regression B98: an upload superseded by a write ends",
            r::b98_superseded_upload_ends,
        )
        .live()
        .scale(2)
        .tag(Tag::Regression),
        Case::new(
            "regression B80: pdfs search finds a new file after a rewrite",
            r::b80_new_file_is_searchable,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B48: an emptied folder can be removed at once",
            r::b48_emptied_folder_removes_at_once,
        )
        .tag(Tag::Regression),
        Case::new(
            "regression B88: pdfs mkdir, rename and rm by local path",
            r::b88_cli_changes_by_local_path,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "pdfs output into a closed pipe ends quietly",
            r::cli_output_into_a_closed_pipe,
        )
        .live()
        .tag(Tag::Cli),
        Case::new(
            "regression B114: a name pdfs rm or rename took away stops resolving",
            r::b114_removed_name_stops_resolving,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B115: pdfs ls reports a file's real size",
            r::b115_ls_reports_the_real_size,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B116: trashing a folder drops the creates queued in its subfolders",
            r::b116_trashed_folder_drops_deeper_creates,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B117: a moved file's queued upload keeps its path",
            r::b117_moved_upload_keeps_its_path,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "regression B119: an uploaded file stays cached",
            r::b119_uploaded_file_stays_cached,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "pdfs copy: a copy on Drive reads back exactly and uploads nothing",
            cli::server_copy,
        )
        .live()
        .tag(Tag::Cli),
        Case::new(
            "regression B256: pdfs copy never copies the version before a save",
            cli::server_copy_never_copies_an_old_version,
        )
        .live()
        .tag(Tag::Regression),
        Case::new(
            "pdfs du counts what is below a folder, trash included",
            cli::folder_size,
        )
        .live()
        .tag(Tag::Cli),
        Case::new(
            "pdfs public-link update keeps the URL and the options not changed",
            cli::public_link_update,
        )
        .live()
        .tag(Tag::Cli),
        Case::new(
            "pdfs trash, restore and delete-forever round trip",
            recovery::trash_restore_round_trip,
        )
        .live()
        .tag(Tag::Cli),
        Case::new(
            "pdfs versions lists and restores an earlier revision",
            recovery::versions_restore,
        )
        .live()
        .tag(Tag::Cli),
        Case::new(
            "regression B320: a write after a lost upload answer makes no conflict",
            faults::b320_write_after_lost_answer,
        )
        .live()
        .scale(2)
        .tag(Tag::Fault),
        Case::new(
            "a daemon killed at any moment loses nothing that was synced",
            faults::killed_daemon,
        )
        .live()
        .scale(3)
        .tag(Tag::Fault),
        Case::new(
            "a write made while the daemon is frozen lands once it thaws",
            faults::write_while_frozen,
        )
        .live()
        .scale(2)
        .tag(Tag::Fault),
        Case::new(
            "perf: one edit, from the write to its revision on Drive",
            perf::one_edit_latency,
        )
        .live()
        .tag(Tag::Perf),
        Case::new(
            "perf: 50 small files, from the writes to all uploaded",
            perf::small_files_upload,
        )
        .live()
        .scale(2)
        .tag(Tag::Perf),
        Case::new(
            "perf: files not on this device, from the open to the first and last byte",
            perf::cold_open_latency,
        )
        .live()
        .tag(Tag::Perf),
        Case::new(
            "perf: a 24 MiB file, from the write to on Drive and back",
            perf::large_upload,
        )
        .live()
        .scale(2)
        .tag(Tag::Perf),
        Case::new(
            "photos: an uploaded photo through the timeline, favorites, an album and the trash",
            photos::photo_round_trip,
        )
        .live()
        .scale(2)
        .tag(Tag::Photos),
        Case::new(
            "perf: a full refresh of the photos timeline",
            photos::timeline_full_refresh,
        )
        .live()
        .tag(Tag::Perf),
        Case::new(
            "durability across a daemon restart",
            r::durability_across_restart,
        )
        .live(),
    ];
    // The restart drill stays last.
    let last = cases.len() - 1;
    cases.splice(last..last, replays::replay_cases());
    cases
}

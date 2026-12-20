//! Safe application of files into a managed installation root.
//!
//! All writes are confined to a canonicalised root directory. Paths are
//! validated by [`gta6rp_domain::path::RelativePath`] before they reach the
//! filesystem, symlinked ancestors are refused, and completed files are placed
//! with a temporary file plus rename so a partial write is never left in place
//! under the final name.
//!
//! MVP 6.3 adds [`InstallPlan`] for comparing a manifest against the local
//! filesystem and determining which files need to be downloaded, verified,
//! or installed.

mod safe_root;
mod update;

pub use safe_root::{
    FreeSpaceInfo, InstallError, InstallJournal, InstallPlan, JournalEntry, SafeRoot,
    ensure_free_space, free_space_info,
};
pub use update::{
    BACKUP_PREFIX, JOURNAL_PREFIX, STAGING_PREFIX, StagedFile, UpdatePaths, apply_staged_files,
    backup_for_journal, pending_journals, remove_directory, rollback_journal, update_paths,
};

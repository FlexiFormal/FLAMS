use ftml_ontology::utils::time::Timestamp;
use ftml_uris::ArchiveId;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[cfg_attr(feature = "typescript", tsify(into_wasm_abi, from_wasm_abi))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FileStateSummary {
    /// number of new, unbuild files
    pub new: u32,
    /// number of files that changed since the last build
    pub stale: u32,
    /// number of files that were deleted since the last build
    pub deleted: u32,
    /// files that have been built and not changed since
    pub up_to_date: u32,
    /// when the files were last built
    pub last_built: Timestamp,
    /// when the source files were changed
    pub last_changed: Timestamp,
}
impl Default for FileStateSummary {
    fn default() -> Self {
        Self {
            new: 0,
            stale: 0,
            up_to_date: 0,
            deleted: 0,
            last_built: Timestamp::zero(),
            last_changed: Timestamp::zero(),
        }
    }
}
impl FileStateSummary {
    pub fn merge(&mut self, other: Self) {
        self.new += other.new;
        self.stale += other.stale;
        self.deleted += other.deleted;
        self.up_to_date += other.up_to_date;
        self.last_built = self.last_built.max(other.last_built);
        self.last_changed = self.last_changed.max(other.last_changed);
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[cfg_attr(feature = "typescript", tsify(into_wasm_abi, from_wasm_abi))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
/// Data about a particular archive
pub struct ArchiveData {
    pub id: ArchiveId,
    #[cfg_attr(feature = "serde", serde(default))]
    /// The git url of the archive's repository
    pub git: Option<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub summary: Option<FileStateSummary>,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[cfg_attr(feature = "typescript", tsify(into_wasm_abi, from_wasm_abi))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
/// Data about a particular archive group
pub struct ArchiveGroupData {
    pub id: ArchiveId,
    #[cfg_attr(feature = "serde", serde(default))]
    pub summary: Option<FileStateSummary>,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[cfg_attr(feature = "typescript", tsify(into_wasm_abi, from_wasm_abi))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
/// Data about a particular directory within an archive
pub struct DirectoryData {
    /// path of the directory relative to the archive's source directory
    pub rel_path: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub summary: Option<FileStateSummary>,
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "typescript", derive(tsify::Tsify))]
#[cfg_attr(feature = "typescript", tsify(into_wasm_abi, from_wasm_abi))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FileData {
    /// path of the file relative to the archive's source directory
    pub rel_path: String,
    /// source file format
    pub format: String,
}

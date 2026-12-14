//! The photo of the open resume: choosing, removing, showing it in the open version, and the
//! pictures the page painter needs.
//!
//! A chosen picture is normalized by `rg_photo` (a square JPEG of at most 600 pixels, named
//! after its bytes) and stored in the resume's asset folder before the header names it. A
//! replaced or removed photo stays in the folder, so undo, redo and restoring a saved state
//! find it again; `rg_store` deletes photo files nothing names when it prunes the history.

use std::path::Path;

use rg_i18n::tr;
use rg_model::{NodeId, NodeValue, Op, VersionPatch};
use rg_photo::{NormalizedPhoto, PhotoError};
use rg_scene::Images;
use rg_store::StoreError;

use crate::change::Change;
use crate::edit::Edit;
use crate::error::Result;
use crate::intent::{DesignPatch, Intent};
use crate::pipeline::load_images;
use crate::session::Session;

/// The extensions of the files offered as the photo: the formats it is made from, and HEIC,
/// which is refused with a message that says what to do.
pub const PHOTO_EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "webp", "heic", "heif"];

/// What the Design tab shows about the photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoView {
    /// The resume has a photo.
    pub has_photo: bool,
    /// The open version shows its photo; it may be on while the resume has none.
    pub shown: bool,
    /// The photo's file is missing or cannot be read, so no page shows it.
    pub unreadable: bool,
    /// The pictures of the page: the photo, when it can be read.
    pub images: Images,
}

/// The pictures of the open resume, read once per photo file.
#[derive(Debug, Default)]
pub(crate) struct PhotoImages {
    /// The photo file the pictures were read for; `None` before the first read and when the
    /// resume has no photo.
    file: Option<String>,
    read: bool,
    images: Images,
}

/// A picture made ready to be the photo: read and normalized, which takes a moment, so the
/// interface does it off its own thread and hands the result to [`Session::set_chosen_photo`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenPhoto(NormalizedPhoto);

impl ChosenPhoto {
    /// The picture in `bytes` (a JPEG, PNG or WebP file), turned upright, cropped to its
    /// centered square, scaled down and stored as a JPEG; see [`Session::set_photo`].
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Ok(Self(rg_photo::normalize(bytes)?))
    }

    /// The picture in the file at `path`. A file too large is refused before it is read.
    pub fn read(path: &Path) -> Result<Self> {
        let io = |source| StoreError::Io {
            path: path.to_path_buf(),
            source,
        };
        let size = std::fs::metadata(path).map_err(io)?.len();
        if size > rg_photo::MAX_FILE_BYTES as u64 {
            let bytes = usize::try_from(size).unwrap_or(usize::MAX);
            return Err(PhotoError::FileTooLarge { bytes }.into());
        }
        Self::from_bytes(&std::fs::read(path).map_err(io)?)
    }
}

impl Session {
    /// The pictures the open resume's pages show, to paint [`Session::page`] with: its photo,
    /// when the file is there and readable. Read from the asset folder once per photo file, so
    /// calling it for every frame is cheap.
    pub fn page_images(&mut self) -> Images {
        let file = self.resume.header.photo.as_ref().map(|p| p.file.clone());
        if !self.photo_images.read || self.photo_images.file != file {
            self.photo_images = PhotoImages {
                images: load_images(&self.shared.store, &self.resume),
                file,
                read: true,
            };
        }
        self.photo_images.images.clone()
    }

    /// Whether the resume has a photo, whether the open version shows it, and its picture.
    pub fn photo(&mut self) -> PhotoView {
        let images = self.page_images();
        let file = self.resume.header.photo.as_ref().map(|p| p.file.as_str());
        PhotoView {
            has_photo: file.is_some(),
            shown: self.design().photo_visible,
            unreadable: file.is_some_and(|file| !images.contains(file)),
            images,
        }
    }

    /// Makes the picture in `bytes` (a JPEG, PNG or WebP file) the resume's photo and shows it in
    /// the open version, as one undo step ("Add photo", "Replace photo"). The picture is turned
    /// upright, cropped to its centered square, scaled down and stored as a JPEG first; a
    /// picture that cannot be used fails with [`SessionError::Photo`](crate::SessionError) and
    /// changes nothing.
    pub fn set_photo(&mut self, bytes: &[u8]) -> Result<Change> {
        self.set_chosen_photo(ChosenPhoto::from_bytes(bytes)?)
    }

    /// Makes a picture made ready with [`ChosenPhoto`] the resume's photo, as
    /// [`Session::set_photo`] does.
    pub fn set_chosen_photo(&mut self, photo: ChosenPhoto) -> Result<Change> {
        let ChosenPhoto(photo) = photo;
        {
            let _writing = self.shared.writes.enter()?;
            self.shared
                .store
                .put_asset(&self.resume.id, &photo.file_name, &photo.bytes)?;
        }
        let reference = photo.reference();
        let mut ops = Vec::new();
        let current = self.resume.header.photo.as_ref();
        if current != Some(&reference) {
            ops.push(Op::SetValue {
                node: NodeId::header(),
                value: NodeValue::Photo(Some(reference)),
            });
        }
        if !self.design().photo_visible {
            ops.push(Op::SetVersion {
                version: self.version.clone(),
                patch: VersionPatch {
                    photo_visible: Some(true),
                    ..VersionPatch::default()
                },
            });
        }
        if ops.is_empty() {
            return Ok(self.unchanged());
        }
        let label = if current.is_some() {
            tr("Replace photo")
        } else {
            tr("Add photo")
        };
        self.commit(Edit::new(label, ops), self.shared.clock.now())
    }

    /// Takes the photo off the resume, in every version, as one undo step ("Remove photo"). Its
    /// file stays, so undo brings it back. A resume without a photo is left as it is.
    pub fn remove_photo(&mut self) -> Result<Change> {
        if self.resume.header.photo.is_none() {
            return Ok(self.unchanged());
        }
        let edit = Edit::new(
            tr("Remove photo"),
            vec![Op::SetValue {
                node: NodeId::header(),
                value: NodeValue::Photo(None),
            }],
        );
        self.commit(edit, self.shared.clock.now())
    }

    /// Shows or hides the photo in the open version ("Show photo", "Hide photo"): the design
    /// intent with only [`DesignPatch::photo_visible`] set.
    pub fn set_photo_visible(&mut self, visible: bool) -> Result<Change> {
        self.apply(Intent::SetDesign(DesignPatch {
            photo_visible: Some(visible),
            ..DesignPatch::default()
        }))
    }
}

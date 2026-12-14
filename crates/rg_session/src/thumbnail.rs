//! Thumbnails of the library: the first page of a resume as a small PNG.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use rg_model::NodeId;
use rg_store::Revision;

use crate::error::{Result, SessionError};
use crate::pipeline::{EditorAids, layout_version, load_images};
use crate::workspace::Workspace;

/// The narrowest and the widest thumbnail made, in pixels.
const WIDTH_RANGE: (u32, u32) = (16, 2048);
/// Thumbnails kept; the cache is emptied when it grows beyond this.
const CACHE_LIMIT: usize = 256;

/// PNGs of rendered first pages by resume and width, each for one file revision: a save gives a
/// new revision and so a new thumbnail, which replaces the old one.
#[derive(Default)]
pub(crate) struct ThumbnailCache(HashMap<(NodeId, u32), CachedPng>);

/// A rendered thumbnail and the revision of the file it shows.
type CachedPng = (Revision, Arc<Vec<u8>>);

pub(crate) type SharedThumbnails = Arc<Mutex<ThumbnailCache>>;

impl Workspace {
    /// The first page of the resume's first version in its main language, drawn on a white sheet
    /// as a PNG `width` pixels wide (limited to 16 to 2048). Cached by the file's revision and
    /// the width. Laying out is the cost: call it off the interface thread.
    pub fn thumbnail(&self, id: &NodeId, width: u32) -> Result<Vec<u8>> {
        let width = width.clamp(WIDTH_RANGE.0, WIDTH_RANGE.1);
        let loaded = self.store.load(id)?;
        if let Some((revision, png)) = self.cached(id, width)
            && revision == loaded.revision
        {
            return Ok(png.as_ref().clone());
        }
        let resume = &loaded.resume;
        let version = resume
            .versions
            .first()
            .map_or_else(NodeId::header, |v| v.id.clone());
        let images = load_images(&self.store, resume);
        let layout = layout_version(
            &self.layouter,
            resume,
            &version,
            &resume.languages.primary,
            &EditorAids::default(),
            &images,
        );
        let page = layout
            .document
            .pages
            .first()
            .ok_or_else(|| SessionError::NotApplicable("The resume has no page".to_owned()))?;
        #[allow(clippy::cast_precision_loss)] // a width of at most 2048 is exact in f32
        let scale = width as f32 / page.size.width;
        let png = rg_raster::render_png(page, &images, scale)
            .map_err(|error| SessionError::NotApplicable(error.to_string()))?;
        let png = Arc::new(png);
        let mut cache = self
            .thumbnails
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if cache.0.len() >= CACHE_LIMIT {
            cache.0.clear();
        }
        cache
            .0
            .insert((id.clone(), width), (loaded.revision, Arc::clone(&png)));
        Ok(png.as_ref().clone())
    }

    fn cached(&self, id: &NodeId, width: u32) -> Option<CachedPng> {
        let cache = self
            .thumbnails
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        cache.0.get(&(id.clone(), width)).cloned()
    }
}

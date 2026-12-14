//! The pictures a document shows, kept beside it rather than in it.

use std::collections::BTreeMap;
use std::sync::Arc;

/// The encoded pictures that the [`ImageItem`](crate::ImageItem)s of a document name, by key.
///
/// It travels next to the [`Document`](crate::Document) to the painter, the PDF writer and the
/// rasterizer, so the scene stays small and the same bytes serve every page and every frame.
/// Every picture is a JPEG file; cloning the map shares the bytes. A key the map lacks paints
/// nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Images {
    jpegs: BTreeMap<String, Arc<Vec<u8>>>,
}

impl Images {
    /// No pictures.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds (or replaces) the JPEG file named `key`.
    pub fn insert_jpeg(&mut self, key: impl Into<String>, bytes: Vec<u8>) {
        self.jpegs.insert(key.into(), Arc::new(bytes));
    }

    /// The JPEG file named `key`.
    pub fn jpeg(&self, key: &str) -> Option<&[u8]> {
        self.jpegs.get(key).map(|bytes| bytes.as_slice())
    }

    /// The JPEG file named `key`, shared.
    pub fn shared_jpeg(&self, key: &str) -> Option<Arc<Vec<u8>>> {
        self.jpegs.get(key).cloned()
    }

    /// Whether a picture is named `key`.
    pub fn contains(&self, key: &str) -> bool {
        self.jpegs.contains_key(key)
    }

    /// Whether there are no pictures.
    pub fn is_empty(&self) -> bool {
        self.jpegs.is_empty()
    }

    /// The keys, in order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.jpegs.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::Images;

    #[test]
    fn a_picture_is_found_by_its_key_and_clones_share_the_bytes() {
        let mut images = Images::new();
        assert!(images.is_empty());
        images.insert_jpeg("photo-1.jpg", vec![0xFF, 0xD8]);
        let copy = images.clone();
        assert_eq!(copy.jpeg("photo-1.jpg"), Some(&[0xFF, 0xD8][..]));
        assert!(std::sync::Arc::ptr_eq(
            &images.shared_jpeg("photo-1.jpg").unwrap(),
            &copy.shared_jpeg("photo-1.jpg").unwrap()
        ));
        assert_eq!(images.jpeg("other.jpg"), None);
        assert_eq!(images.keys().collect::<Vec<_>>(), ["photo-1.jpg"]);
    }
}

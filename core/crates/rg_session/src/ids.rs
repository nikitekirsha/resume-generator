//! One source of node ids shared by the workspace and its sessions.

use std::sync::{Arc, Mutex, PoisonError};

use rg_model::{IdSource, NodeId};

/// A cloneable handle to one id source.
#[derive(Clone)]
pub(crate) struct SharedIds(Arc<Mutex<Box<dyn IdSource + Send>>>);

impl SharedIds {
    pub(crate) fn new(source: impl IdSource + Send + 'static) -> Self {
        Self(Arc::new(Mutex::new(Box::new(source))))
    }
}

impl IdSource for SharedIds {
    fn next_id(&mut self) -> NodeId {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .next_id()
    }
}

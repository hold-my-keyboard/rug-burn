//! Shapes that are already built, shared between wheels, sides and shells.
//!
//! The finest level is made again on every start (it takes milliseconds), the simpler ones come from
//! the disk cache of [`simplify`]. Nothing here keeps a mesh alive that nobody uses any more.

use crate::mesh::MeshData;
use crate::simplify;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError, Weak};

/// Levels of detail every shape comes with.
pub const LEVELS: usize = 4;

/// A mesh with its simpler versions.
#[derive(Clone, Debug)]
pub struct Shape {
    /// The same key always names the same mesh, on every wheel, side and shell: share its handles.
    pub key: String,
    /// Level 0 is the most detailed; always four.
    pub lods: Arc<Vec<MeshData>>,
}

type Known = HashMap<String, Weak<Vec<MeshData>>>;

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn known() -> std::sync::MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The shape called `key`, built with `make` when nobody has it. The key must name everything the
/// result depends on.
pub fn shape(key: String, make: impl FnOnce() -> MeshData) -> Shape {
    shape_with_levels(key, || simplify::levels(&make(), LEVELS))
}

/// Like [`shape`], for generators that make their simpler versions themselves.
pub fn shape_with_levels(key: String, make: impl FnOnce() -> Vec<MeshData>) -> Shape {
    let found = known().get(&key).and_then(Weak::upgrade);
    let lods = found.unwrap_or_else(|| {
        let made = Arc::new(make());
        known().insert(key.clone(), Arc::downgrade(&made));
        made
    });
    Shape { key, lods }
}

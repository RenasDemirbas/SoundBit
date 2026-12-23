//! Version 3 adds the modal voice (kalimba, guitar, piano) and the instrument setting `let_ring`.
//!
//! The new field is optional and defaults to "off", so a version 2 song loads unchanged and
//! sounds exactly as before. Older builds would not know the voice and would silently drop
//! `let_ring`, which is why the version changed.

use serde_json::Value;

/// Nothing to rewrite: the missing fields take their defaults when the song is read.
pub(super) fn migrate(_song: &mut Value) {}

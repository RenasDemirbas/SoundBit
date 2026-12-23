//! Version 3 adds the flute and modal voices, vibrato that fades in and moves the loudness, and
//! the instrument settings `let_ring` and `humanize`.
//!
//! Every new field is optional and defaults to "off", so a version 2 song loads unchanged and
//! sounds exactly as before. Older builds would not know the voices and would silently drop the
//! other settings, which is why the version changed.

use serde_json::Value;

/// Nothing to rewrite: the missing fields take their defaults when the song is read.
pub(super) fn migrate(_song: &mut Value) {}

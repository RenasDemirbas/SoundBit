//! Version 3 adds the instrument setting `humanize`.
//!
//! It is optional and defaults to "off", so a version 2 song loads unchanged and sounds exactly
//! as before. Older builds would silently drop it, which is why the version changed.

use serde_json::Value;

/// Nothing to rewrite: the missing fields take their defaults when the song is read.
pub(super) fn migrate(_song: &mut Value) {}

//! Version 4 lets notes sound beyond the end of their bar.
//!
//! Every version 3 song is a valid version 4 song that sounds exactly as before. Older builds
//! reject notes that reach over the bar line, which is why the version changed.

use serde_json::Value;

/// Nothing to rewrite.
pub(super) fn migrate(_song: &mut Value) {}

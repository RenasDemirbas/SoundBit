//! Version 3 adds volume curves (`volume_curve`) to tracks.
//!
//! The new field is optional and defaults to "none", so a version 2 song loads unchanged and
//! sounds exactly as before. Older builds would silently drop the curves, which is why the
//! version changed.

use serde_json::Value;

/// Nothing to rewrite: the missing field takes its default when the song is read.
pub(super) fn migrate(_song: &mut Value) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_the_song_untouched() {
        let mut song = serde_json::json!({"tracks": [{"id": 1, "name": "T", "volume": 70}]});
        let before = song.clone();
        migrate(&mut song);
        assert_eq!(song, before);
    }
}

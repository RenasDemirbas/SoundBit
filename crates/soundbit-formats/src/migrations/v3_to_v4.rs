//! Version 4 lets notes sound beyond the end of their bar and adds the sustain pedal (`pedal`) to
//! patterns, tempo changes (`tempo_points`) to songs and volume curves (`volume_curve`) to tracks.
//!
//! The new fields are optional and default to "off", so a version 3 song loads unchanged and
//! sounds exactly as before. Older builds reject notes that reach over the bar line and would
//! silently drop the rest, which is why the version changed.

use serde_json::Value;

/// Nothing to rewrite: the missing field takes its default when the song is read.
pub(super) fn migrate(_song: &mut Value) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_the_song_untouched() {
        let mut song = serde_json::json!({"patterns": [{"id": 1, "notes": []}]});
        let before = song.clone();
        migrate(&mut song);
        assert_eq!(song, before);
    }
}

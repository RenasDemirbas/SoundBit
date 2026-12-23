//! Version 3 lets notes sound beyond the end of their bar.
//!
//! The layout is the same, and every version 2 song is a valid version 3 song that sounds
//! exactly as before. Older builds reject notes that reach over the bar line, so the version
//! changed to make them say "made by a newer version" instead of "invalid note".

use serde_json::Value;

/// Nothing to rewrite: in version 2 every note ends within its bar.
pub(super) fn migrate(_song: &mut Value) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_the_song_untouched() {
        let mut song = serde_json::json!({"patterns": [{"id": 1, "notes": [{"length": 16}]}]});
        let before = song.clone();
        migrate(&mut song);
        assert_eq!(song, before);
    }
}

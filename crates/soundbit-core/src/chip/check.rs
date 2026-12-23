//! Checking a song against its chip profile.

use std::collections::HashSet;

use thiserror::Error;

use super::Channel;
use crate::pattern::most_at_once;
use crate::{PatternId, PlacedNote, Song, Track, TrackId, VoiceKind};

/// A way in which a song breaks the limits of its chip profile.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ProfileViolation {
    /// The song has more tracks than the profile has channels.
    #[error("the {profile} profile has {max} channels, but the song has {tracks} tracks")]
    TooManyTracks {
        /// Profile name.
        profile: &'static str,
        /// Tracks in the song.
        tracks: usize,
        /// Channels in the profile.
        max: usize,
    },

    /// A pattern on a track uses a voice its channel cannot produce.
    #[error(
        "{track} plays on the {channel} channel, which cannot produce {voice} voices, but \
         {pattern} at bar {bar} uses one"
    )]
    VoiceNotAllowed {
        /// The offending track.
        track: TrackId,
        /// Channel name.
        channel: &'static str,
        /// First bar where the problem occurs.
        bar: u16,
        /// The offending pattern.
        pattern: PatternId,
        /// The voice kind used.
        voice: VoiceKind,
    },

    /// A pattern on a track plays more notes at once than its channel allows.
    #[error(
        "{track} plays on the {channel} channel, which plays {max} note(s) at a time, but \
         {pattern} at bar {bar} plays {needed}{}",
        held_hint(*held)
    )]
    TooManyNotes {
        /// The offending track.
        track: TrackId,
        /// Channel name.
        channel: &'static str,
        /// First bar where the problem occurs.
        bar: u16,
        /// The offending pattern.
        pattern: PatternId,
        /// Notes sounding at once.
        needed: usize,
        /// Notes among them that are held from earlier bars, by a long note or the pedal.
        held: usize,
        /// Notes the channel allows at once.
        max: usize,
    },
}

fn held_hint(held: usize) -> String {
    match held {
        0 => String::new(),
        _ => format!(", counting {held} held from earlier bars"),
    }
}

/// All profile violations of `song`. Each pattern is reported once per track, at the first bar
/// where it appears.
pub(crate) fn violations(song: &Song) -> Vec<ProfileViolation> {
    let profile = song.chip_profile();
    let Some(channels) = profile.channels() else {
        return Vec::new();
    };

    let mut found = Vec::new();
    if song.track_count() > channels.len() {
        found.push(ProfileViolation::TooManyTracks {
            profile: profile.name(),
            tracks: song.track_count(),
            max: channels.len(),
        });
    }

    for ((track, _), channel) in song.tracks().zip(channels) {
        check_track(song, track, channel, &mut found);
    }
    found
}

fn check_track(song: &Song, track: TrackId, channel: &Channel, found: &mut Vec<ProfileViolation>) {
    let steps_per_bar = u32::from(song.timing().steps_per_bar());
    let notes = song.placed_notes(track);
    let mut held: Vec<PlacedNote> = Vec::new();
    let (mut wrong_voice, mut too_many) = (HashSet::new(), HashSet::new());
    let clips = song.track(track).into_iter().flat_map(Track::clips);
    for (bar, pattern_id) in clips {
        let voice = song
            .pattern(pattern_id)
            .and_then(|pattern| song.instrument(pattern.instrument))
            .map(|instrument| instrument.voice.kind());
        if let Some(voice) = voice
            && !channel.voices.contains(&voice)
            && wrong_voice.insert(pattern_id)
        {
            found.push(ProfileViolation::VoiceNotAllowed {
                track,
                channel: channel.name,
                bar,
                pattern: pattern_id,
                voice,
            });
        }
        let bar_start = u32::from(bar) * steps_per_bar;
        held.retain(|note| note.release > bar_start);
        let first = notes.partition_point(|note| note.bar < bar);
        let own = notes[first..]
            .iter()
            .copied()
            .take_while(|note| note.bar == bar);
        let sounding = held.iter().copied().chain(own.clone());
        let needed = most_at_once(sounding.map(|note| (note.start.max(bar_start), note.release)));
        if needed > channel.polyphony && too_many.insert(pattern_id) {
            found.push(ProfileViolation::TooManyNotes {
                track,
                channel: channel.name,
                bar,
                pattern: pattern_id,
                needed,
                held: held.len(),
                max: channel.polyphony,
            });
        }
        held.extend(own);
    }
}

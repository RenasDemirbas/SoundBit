//! Notes held over a bar line, for starting playback in the middle of them.

use crate::schedule::NoteEvent;

/// A note that sounds beyond the bar it starts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HeldNote {
    /// Index of its event.
    event: usize,
    on: u64,
    until: u64,
    /// The latest end of this note and all held notes before it, which bounds the search.
    latest_end: u64,
}

/// The held notes of a track, in start order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct HeldNotes(Vec<HeldNote>);

impl HeldNotes {
    /// Finds the held notes among `events`, which are in start order.
    pub(crate) fn collect(events: &[NoteEvent]) -> Self {
        let mut latest_end = 0;
        let held = events.iter().enumerate().filter_map(|(index, event)| {
            let until = event.held_until?;
            latest_end = until.max(latest_end);
            Some(HeldNote {
                event: index,
                on: event.on,
                until,
                latest_end,
            })
        });
        Self(held.collect())
    }

    // RT-SAFE
    /// Indexes of the events that started before `position` and are still held there, the
    /// latest one first.
    pub(crate) fn sounding_at(&self, position: u64) -> impl Iterator<Item = usize> + '_ {
        let started = self.0.partition_point(|note| note.on < position);
        self.0[..started]
            .iter()
            .rev()
            .take_while(move |note| note.latest_end > position)
            .filter(move |note| note.until > position)
            .map(|note| note.event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(on: u64, held_until: Option<u64>) -> NoteEvent {
        NoteEvent {
            on,
            key_off: held_until.unwrap_or(on + 1),
            off: held_until.unwrap_or(on + 1),
            held_until,
            patch: 0,
            pitch: 60,
            velocity: 1.0,
            detune: 0.0,
        }
    }

    #[test]
    fn finds_the_notes_held_at_a_position() {
        let events = [
            event(0, Some(100)),
            event(10, None),
            event(20, Some(30)),
            event(50, Some(60)),
        ];
        let held = HeldNotes::collect(&events);
        let at = |position| held.sounding_at(position).collect::<Vec<_>>();
        assert_eq!(at(0), []);
        assert_eq!(at(25), [2, 0]);
        assert_eq!(at(55), [3, 0]);
        assert_eq!(at(60), [0]);
        assert_eq!(at(100), []);
    }
}

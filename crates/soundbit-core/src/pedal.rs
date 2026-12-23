//! The sustain pedal: the times in a pattern at which it is down.

use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use crate::ModelError;

/// A time during which the sustain pedal is down.
///
/// Notes released while it is down ring on until it is lifted. A span may reach beyond the end
/// of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PedalSpan {
    /// Step at which the pedal goes down, counted from 0 within the bar.
    pub start: u16,
    /// Steps until it is lifted.
    pub length: NonZeroU16,
}

impl PedalSpan {
    /// Creates a span.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::EmptyPedalSpan`] if `length` is 0.
    pub fn new(start: u16, length: u16) -> Result<Self, ModelError> {
        let length = NonZeroU16::new(length).ok_or(ModelError::EmptyPedalSpan { start })?;
        Ok(Self { start, length })
    }

    /// The step at which the pedal is lifted.
    pub fn end(&self) -> u32 {
        u32::from(self.start) + u32::from(self.length.get())
    }
}

/// Sorts spans by start and checks that the pedal is never pressed while it is already down.
pub(crate) fn sorted(mut spans: Vec<PedalSpan>) -> Result<Vec<PedalSpan>, ModelError> {
    spans.sort_by_key(|span| span.start);
    match spans
        .windows(2)
        .find(|pair| u32::from(pair[1].start) < pair[0].end())
    {
        Some(pair) => Err(ModelError::OverlappingPedal {
            start: pair[1].start,
            previous: pair[0].start,
        }),
        None => Ok(spans),
    }
}

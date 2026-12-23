//! The sustain pedal, exactly or as a list of changes.

use schemars::JsonSchema;
use serde::Deserialize;
use soundbit_app::model::PedalSpan;

/// A time during which the pedal is down.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
pub(crate) struct PedalInput {
    /// Step at which the pedal goes down, counted from 0. Must be inside the bar.
    pub(crate) start: u16,
    /// Steps until it is lifted. May reach past the end of the bar.
    pub(crate) length: u16,
}

/// Converts spans, naming the position of the first invalid one.
pub(crate) fn spans(inputs: &[PedalInput]) -> Result<Vec<PedalSpan>, String> {
    inputs
        .iter()
        .enumerate()
        .map(|(index, input)| {
            PedalSpan::new(input.start, input.length)
                .map_err(|error| format!("spans[{index}]: {error}"))
        })
        .collect()
}

/// Spans for a pedal that is pressed anew at each of these steps and stays down until the next
/// one or the end of the bar.
pub(crate) fn changes_at(steps: &[u16], steps_per_bar: u16) -> Result<Vec<PedalSpan>, String> {
    let mut steps = steps.to_vec();
    steps.sort_unstable();
    steps.dedup();
    if let Some(late) = steps.iter().find(|&&step| step >= steps_per_bar) {
        return Err(format!(
            "change_at: step {late} is not in the bar; steps are numbered from 0 to {}",
            steps_per_bar - 1
        ));
    }
    let ends = steps.iter().skip(1).copied().chain([steps_per_bar]);
    steps
        .iter()
        .zip(ends)
        .map(|(&start, end)| PedalSpan::new(start, end - start).map_err(|error| error.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(spans: &[PedalSpan]) -> Vec<(u16, u16)> {
        spans
            .iter()
            .map(|span| (span.start, span.length.get()))
            .collect()
    }

    #[test]
    fn changes_fill_the_bar() {
        let once = changes_at(&[0], 16).expect("valid");
        assert_eq!(pairs(&once), [(0, 16)]);
        let twice = changes_at(&[8, 2, 8], 16).expect("valid");
        assert_eq!(pairs(&twice), [(2, 6), (8, 8)]);
        let error = changes_at(&[0, 16], 16).expect_err("outside the bar");
        assert!(error.contains("from 0 to 15"), "{error}");
    }

    #[test]
    fn errors_name_the_span() {
        let input = |start, length| PedalInput { start, length };
        let error = spans(&[input(0, 4), input(4, 0)]).expect_err("empty span");
        assert!(error.starts_with("spans[1]: "), "{error}");
    }
}

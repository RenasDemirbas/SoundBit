//! Songs compiled into sample-accurate playback plans.

use soundbit_core::{InstrumentId, PlacedNote, Reverb, Song, Track, TrackId};
use soundbit_dsp::ReverbParams;

use crate::clock::StepClock;
use crate::curve::Curve;
use crate::error::{EngineError, check_sample_rate};
use crate::held::HeldNotes;
use crate::humanize::{self, NotePlace};
use crate::patch::Patch;

/// A note with absolute sample positions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NoteEvent {
    /// Sample at which the note starts.
    pub(crate) on: u64,
    /// Sample at which the note ends, as if a key was let go.
    pub(crate) key_off: u64,
    /// Sample at which the note is released: `key_off`, or later if the pedal is down then.
    pub(crate) off: u64,
    /// Written end of a note that is held beyond its bar. Such a note is started again when
    /// playback jumps into it.
    pub(crate) held_until: Option<u64>,
    /// Index into [`Schedule::patches`].
    pub(crate) patch: usize,
    /// MIDI pitch.
    pub(crate) pitch: u8,
    /// Velocity as a gain in `(0, 1]`.
    pub(crate) velocity: f32,
    /// Deviation from the pitch in semitones.
    pub(crate) detune: f64,
}

/// Everything one track plays, in start order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrackPlan {
    pub(crate) gain: f32,
    /// Multiplies `gain` over time.
    pub(crate) curve: Curve,
    pub(crate) events: Vec<NoteEvent>,
    pub(crate) held: HeldNotes,
}

/// Converts between bar positions and sample positions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionMap {
    clock: StepClock,
    steps_per_bar: u64,
}

impl PositionMap {
    /// Sample at which `bar` begins.
    pub fn bar_start(&self, bar: u16) -> u64 {
        self.clock.sample_at(u64::from(bar) * self.steps_per_bar)
    }

    /// Position of `sample` in bars (fractional), ignoring swing.
    pub fn bars_at(&self, sample: u64) -> f64 {
        self.clock.step_at(sample) as f64 / self.steps_per_bar as f64
    }
}

/// A song compiled for playback at one sample rate.
///
/// Instruments become DSP patches and notes become events at exact sample positions. Built off
/// the audio thread; the engine only reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    sample_rate: u32,
    patches: Vec<Patch>,
    tracks: Vec<TrackPlan>,
    end: u64,
    last_off: u64,
    clock: StepClock,
    steps_per_bar: u64,
    loop_region: Option<(u64, u64)>,
    reverb: ReverbParams,
    uses_reverb: bool,
}

impl Schedule {
    /// Compiles `song` for playback at `sample_rate`.
    ///
    /// # Errors
    ///
    /// Returns [`EngineError::InvalidSampleRate`] for unsupported sample rates.
    pub fn compile(song: &Song, sample_rate: u32) -> Result<Self, EngineError> {
        check_sample_rate(sample_rate)?;
        let clock = StepClock::new(song.timing(), &song.tempo_map(), sample_rate);
        let steps_per_bar = u64::from(song.timing().steps_per_bar());

        let instrument_ids: Vec<InstrumentId> = song.instruments().map(|(id, _)| id).collect();
        let patches: Vec<Patch> = song
            .instruments()
            .map(|(_, instrument)| Patch::compile(instrument, sample_rate))
            .collect();
        let uses_reverb = patches.iter().any(|patch| patch.reverb_send > 0.0);
        let end = clock.sample_at(u64::from(song.length_bars()) * steps_per_bar);
        let loop_region = song.loop_range().map(|range| {
            let bar = |bar: u16| clock.sample_at(u64::from(bar) * steps_per_bar);
            (bar(range.start()), bar(range.end()))
        });
        let planner = Planner {
            song,
            clock: clock.clone(),
            instrument_ids,
            sample_rate,
            end,
            loop_region,
        };
        let tracks: Vec<TrackPlan> = song
            .tracks()
            .map(|(id, track)| planner.plan(id, track))
            .collect();
        let offs = tracks
            .iter()
            .flat_map(|plan| &plan.events)
            .map(|event| event.off);
        let last_off = offs.max().unwrap_or(0).max(end);

        Ok(Self {
            sample_rate,
            patches,
            tracks,
            end,
            last_off,
            clock,
            steps_per_bar,
            loop_region,
            reverb: reverb_params(song.reverb()),
            uses_reverb,
        })
    }

    /// Silences all tracks except the one at `index`. Everything else, such as the length and the
    /// reverb, stays as it is.
    pub(crate) fn keep_only(&mut self, index: usize) {
        for (other, plan) in self.tracks.iter_mut().enumerate() {
            if other != index {
                plan.events.clear();
                plan.held = HeldNotes::default();
            }
        }
    }

    /// Converts between bars and samples for this schedule. Cheap to copy, so it can be kept
    /// on the control side after the schedule moves to the audio thread.
    pub fn position_map(&self) -> PositionMap {
        PositionMap {
            clock: self.clock.clone(),
            steps_per_bar: self.steps_per_bar.max(1),
        }
    }

    /// The song's loop region in samples, if it has one.
    pub fn loop_region(&self) -> Option<(u64, u64)> {
        self.loop_region
    }

    /// What playback repeats when looping: the loop region, or the whole song if it has none.
    /// `None` if there is nothing to repeat.
    pub(crate) fn repeated_region(&self) -> Option<(u64, u64)> {
        self.loop_region
            .or(Some((0, self.end)))
            .filter(|&(start, end)| start < end)
    }

    /// Sample rate the schedule was compiled for.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Sample at which the arrangement ends. Held and releasing notes may ring on after it.
    pub fn end_sample(&self) -> u64 {
        self.end
    }

    /// Sample at which the last note is released, at least [`Schedule::end_sample`]. The pedal can
    /// hold notes beyond the last bar.
    pub fn last_release(&self) -> u64 {
        self.last_off
    }

    /// The song's reverb room.
    pub(crate) fn reverb(&self) -> ReverbParams {
        self.reverb
    }

    /// Whether any instrument sends to the reverb. Songs that don't skip it entirely.
    pub(crate) fn uses_reverb(&self) -> bool {
        self.uses_reverb
    }

    /// Whether any instrument lets notes ring until they have died away.
    pub(crate) fn rings(&self) -> bool {
        self.patches.iter().any(Patch::rings)
    }

    pub(crate) fn patches(&self) -> &[Patch] {
        &self.patches
    }

    pub(crate) fn tracks(&self) -> &[TrackPlan] {
        &self.tracks
    }
}

fn reverb_params(room: Reverb) -> ReverbParams {
    ReverbParams {
        size: f32::from(room.size.get()) / 100.0,
        damping: f32::from(room.damping.get()) / 100.0,
    }
}

/// Turns tracks into note events.
struct Planner<'a> {
    song: &'a Song,
    clock: StepClock,
    /// Instruments in the order of the patches.
    instrument_ids: Vec<InstrumentId>,
    sample_rate: u32,
    end: u64,
    loop_region: Option<(u64, u64)>,
}

impl Planner<'_> {
    fn plan(&self, id: TrackId, track: &Track) -> TrackPlan {
        let settings = track.settings();
        if settings.muted {
            return TrackPlan {
                gain: 0.0,
                curve: Curve::default(),
                events: Vec::new(),
                held: HeldNotes::default(),
            };
        }
        let placed = self.song.placed_notes(id);
        let mut events: Vec<NoteEvent> = placed
            .iter()
            .filter_map(|note| self.plan_note(id, note))
            .collect();
        // Notes come in start order, but humanized ones may overtake each other.
        events.sort_by_key(|event| event.on);
        TrackPlan {
            gain: f32::from(settings.volume.get()) / 100.0,
            curve: self.plan_curve(track),
            held: HeldNotes::collect(&events),
            events,
        }
    }

    fn plan_curve(&self, track: &Track) -> Curve {
        let steps_per_bar = self.song.timing().steps_per_bar();
        Curve::new(track.volume_curve().iter().map(|point| {
            let step = point.at.to_steps(steps_per_bar);
            let level = f64::from(point.percent.get()) / 100.0;
            (self.clock.straight_at(u64::from(step)), level)
        }))
    }

    fn plan_note(&self, track: TrackId, placed: &PlacedNote) -> Option<NoteEvent> {
        let instrument = self.song.instrument(placed.instrument)?;
        let patch = self
            .instrument_ids
            .iter()
            .position(|&instrument| instrument == placed.instrument)?;
        let step = u64::from(placed.start);
        let key_off = self.clock.sample_at(u64::from(placed.end));
        let mut event = NoteEvent {
            on: self.clock.sample_at(step),
            key_off,
            off: self.clock.sample_at(u64::from(placed.release)),
            held_until: placed.held.then_some(key_off),
            patch,
            pitch: placed.note.pitch.get(),
            velocity: f32::from(placed.note.velocity.get()) / 127.0,
            detune: 0.0,
        };
        let place = NotePlace {
            step,
            track: track.get(),
            pitch: event.pitch,
        };
        let section = humanize::section(event.on, self.loop_region, self.end);
        humanize::apply(
            &mut event,
            instrument.humanize,
            place,
            section,
            self.sample_rate,
        );
        Some(event)
    }
}

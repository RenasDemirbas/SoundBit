//! Shared fixtures for engine integration tests.

#![allow(
    dead_code,
    reason = "each test binary uses a different subset of the helpers"
)]
#![allow(
    clippy::expect_used,
    reason = "fixtures panic on invalid test data by design"
)]

use soundbit_core::{
    Bpm, DutyCycle, EnvelopeTime, Filter, FilterCutoff, FilterEnvelopeDepth, FilterMode,
    FilterResonance, FluteVoice, FmMultiple, FmOperator, FmTotalLevel, FmVoice, Humanize,
    HumanizePitch, HumanizeTiming, HumanizeVolume, Instrument, Level, LoopRange, ModalModel,
    ModalVoice, NoiseMode, Note, Pattern, PedalSpan, PitchEnvelope, PitchSweep, Reverb, ReverbSend,
    RoomSize, Song, SongPosition, Swing, TempoChange, TempoPoint, TimeSettings, TrackSettings,
    Unison, UnisonDetune, UnisonVoices, Vibrato, VibratoDepth, VibratoRate, Voice, VolumePoint,
    Wavetable,
};

fn note(name: &str, start: u16, length: u16) -> Note {
    Note::new(name.parse().expect("valid note name"), start, length).expect("non-zero length")
}

/// Adds an instrument, a pattern with `notes`, and a track playing it on bars 0 and 1.
fn add_part(song: &mut Song, name: &str, voice: Voice, notes: &[Note]) {
    add_instrument_part(song, Instrument::new(name, voice), notes);
}

fn add_instrument_part(song: &mut Song, instrument: Instrument, notes: &[Note]) {
    let name = instrument.name.clone();
    let name = name.as_str();
    let instrument = song.add_instrument(instrument).expect("room");
    let mut pattern = Pattern::new(name, instrument);
    pattern.set_notes(notes.to_vec()).expect("valid notes");
    let pattern = song.add_pattern(pattern).expect("valid pattern");
    let track = song.add_track(TrackSettings::new(name)).expect("room");
    for bar in 0..2 {
        song.place_clip(track, bar, pattern).expect("valid clip");
    }
}

fn bell() -> FmVoice {
    let modulator = |multiple: u8, level: u8| FmOperator {
        multiple: FmMultiple::new(multiple).expect("in range"),
        total_level: FmTotalLevel::new(level).expect("in range"),
        ..FmOperator::default()
    };
    FmVoice {
        algorithm: soundbit_core::FmAlgorithm::new(4).expect("in range"),
        operators: [
            modulator(3, 24),
            modulator(1, 0),
            modulator(7, 40),
            modulator(2, 6),
        ],
        ..FmVoice::default()
    }
}

/// Two bars at 150 bpm with swing, using every voice kind: pulse, triangle, noise (both
/// modes), wavetable, FM, and a sawtooth + sine chord.
pub(crate) fn showcase_song() -> Song {
    let mut song = Song::new("Showcase");
    song.set_timing(TimeSettings {
        bpm: Bpm::new(150).expect("in range"),
        swing: Swing::new(20).expect("in range"),
        ..TimeSettings::default()
    })
    .expect("empty song accepts any timing");

    let lead = Voice::Pulse {
        duty: DutyCycle::Quarter,
    };
    add_part(
        &mut song,
        "Lead",
        lead,
        &[
            note("C5", 0, 2),
            note("E5", 4, 2),
            note("G5", 8, 2),
            note("C6", 12, 4),
        ],
    );
    add_part(
        &mut song,
        "Bass",
        Voice::Triangle,
        &[note("C3", 0, 6), note("G2", 8, 6)],
    );
    add_part(
        &mut song,
        "Kick",
        Voice::Noise {
            mode: NoiseMode::Long,
        },
        &[note("C4", 0, 1), note("C4", 8, 1)],
    );
    add_part(
        &mut song,
        "Hat",
        Voice::Noise {
            mode: NoiseMode::Short,
        },
        &[note("C8", 4, 1), note("C8", 12, 1)],
    );
    add_part(
        &mut song,
        "Wave",
        Voice::Wavetable(Wavetable::triangle()),
        &[note("E4", 0, 8)],
    );
    add_part(
        &mut song,
        "Bell",
        Voice::Fm(bell()),
        &[note("G5", 2, 2), note("C6", 10, 2)],
    );
    add_part(&mut song, "Saw", Voice::Sawtooth, &[note("C4", 0, 16)]);
    add_part(&mut song, "Sine", Voice::Sine, &[note("G4", 0, 16)]);
    song
}

fn ms(value: u16) -> EnvelopeTime {
    EnvelopeTime::new(value).expect("in range")
}

/// Two bars using every sound-shaping feature: a pitch-swept sine kick, a vibrato lead, a
/// unison saw pad through a swept resonant low-pass, an FM bell with unison, and reverb.
pub(crate) fn shaped_song() -> Song {
    let mut song = Song::new("Shaped");
    song.set_reverb(Reverb {
        size: RoomSize::new(80).expect("in range"),
        ..Reverb::default()
    });
    let send = |percent| ReverbSend::new(percent).expect("in range");

    let mut kick = Instrument::new("Kick", Voice::Sine);
    kick.pitch_envelope = PitchEnvelope {
        semitones: PitchSweep::new(36).expect("in range"),
        time: ms(60),
    };
    add_instrument_part(&mut song, kick, &[note("C2", 0, 2), note("C2", 8, 2)]);

    let mut lead = Instrument::new(
        "Lead",
        Voice::Pulse {
            duty: DutyCycle::Quarter,
        },
    );
    lead.vibrato = Vibrato {
        depth: VibratoDepth::new(40).expect("in range"),
        rate: VibratoRate::new(60).expect("in range"),
        delay: ms(100),
        ..Vibrato::default()
    };
    lead.reverb_send = send(40);
    add_instrument_part(&mut song, lead, &[note("E5", 0, 8), note("G5", 8, 8)]);

    let mut pad = Instrument::new("Pad", Voice::Sawtooth);
    pad.unison = Unison {
        voices: UnisonVoices::new(3).expect("in range"),
        detune: UnisonDetune::new(20).expect("in range"),
    };
    pad.filter = Filter {
        mode: FilterMode::LowPass,
        cutoff: FilterCutoff::new(400).expect("in range"),
        resonance: FilterResonance::new(60).expect("in range"),
        envelope_depth: FilterEnvelopeDepth::new(36).expect("in range"),
    };
    pad.reverb_send = send(70);
    add_instrument_part(&mut song, pad, &[note("C4", 0, 16), note("G4", 0, 16)]);

    let mut bell = Instrument::new("Bell", Voice::Fm(bell()));
    bell.unison = Unison {
        voices: UnisonVoices::new(2).expect("in range"),
        ..Unison::default()
    };
    bell.filter = Filter {
        mode: FilterMode::HighPass,
        cutoff: FilterCutoff::new(300).expect("in range"),
        ..Filter::default()
    };
    bell.reverb_send = send(100);
    add_instrument_part(&mut song, bell, &[note("C6", 4, 2), note("G5", 12, 2)]);
    song
}

/// Three bars at 150 bpm with swing. A wobbling pad holds a chord over both bar lines and past the
/// end, and a lead holds a note into a bar that starts with the same pitch.
pub(crate) fn held_song() -> Song {
    let mut song = Song::new("Held");
    song.set_timing(TimeSettings {
        bpm: Bpm::new(150).expect("in range"),
        swing: Swing::new(20).expect("in range"),
        ..TimeSettings::default()
    })
    .expect("empty song accepts any timing");
    let mut pad = Instrument::new("Pad", Voice::Sawtooth);
    pad.envelope.attack = ms(200);
    pad.vibrato = Vibrato {
        depth: VibratoDepth::new(30).expect("in range"),
        delay: ms(300),
        ..Vibrato::default()
    };
    pad.reverb_send = ReverbSend::new(40).expect("in range");
    let pad = song.add_instrument(pad).expect("room");
    let lead = song
        .add_instrument(Instrument::new("Lead", Voice::Sine))
        .expect("room");
    let mut parts = [
        (pad, 0, vec![note("C4", 4, 48), note("G4", 8, 30)]),
        (lead, 1, vec![note("E5", 0, 6), note("A5", 10, 12)]),
        (lead, 2, vec![note("A5", 0, 4), note("C5", 13, 2)]),
    ];
    let tracks =
        ["Pad", "Lead"].map(|name| song.add_track(TrackSettings::new(name)).expect("room"));
    for (instrument, bar, notes) in &mut parts {
        let mut pattern = Pattern::new("Part", *instrument);
        pattern
            .set_notes(std::mem::take(notes))
            .expect("valid notes");
        let pattern = song.add_pattern(pattern).expect("valid pattern");
        let track = tracks[usize::from(*instrument != pad)];
        song.place_clip(track, *bar, pattern).expect("valid clip");
    }
    song
}

/// Two bars of a piano that changes its pedal at every chord, once over the bar line, and of a
/// pulse whose notes only the pedal holds.
pub(crate) fn pedal_song() -> Song {
    let mut song = Song::new("Pedal");
    let mut piano = Instrument::new("Piano", Voice::Modal(ModalVoice::new(ModalModel::Piano)));
    piano.envelope.release = ms(120);
    piano.reverb_send = ReverbSend::new(30).expect("in range");
    let pulse = Instrument::new(
        "Pulse",
        Voice::Pulse {
            duty: DutyCycle::Quarter,
        },
    );
    let chords = vec![
        note("C3", 0, 6),
        note("E4", 0, 2),
        note("G4", 2, 2),
        note("C5", 4, 1),
        note("A2", 8, 8),
        note("E4", 8, 1),
        note("A4", 10, 1),
        note("E4", 12, 1),
    ];
    let parts = [
        (piano, chords, vec![(0, 8), (8, 12)]),
        (
            pulse,
            vec![note("C5", 1, 1), note("G5", 3, 1)],
            vec![(2, 7)],
        ),
    ];
    for (instrument, notes, pedal) in parts {
        let name = instrument.name.clone();
        let instrument = song.add_instrument(instrument).expect("room");
        let mut pattern = Pattern::new(name.clone(), instrument);
        pattern.set_notes(notes).expect("valid notes");
        let spans = pedal
            .into_iter()
            .map(|(start, length)| PedalSpan::new(start, length));
        pattern
            .set_pedal(spans.collect::<Result<_, _>>().expect("not empty"))
            .expect("no overlap");
        let pattern = song.add_pattern(pattern).expect("valid pattern");
        let track = song.add_track(TrackSettings::new(name)).expect("room");
        for bar in 0..2 {
            song.place_clip(track, bar, pattern).expect("valid clip");
        }
    }
    song
}

/// The showcase song with a tempo that jumps, speeds up and slows down again.
pub(crate) fn tempo_song() -> Song {
    let mut song = showcase_song();
    let point = |bar, step, bpm, change| TempoPoint {
        at: SongPosition::new(bar, step),
        bpm: Bpm::new(bpm).expect("in range"),
        change,
    };
    song.set_tempo_points(vec![
        point(0, 4, 97, TempoChange::Jump),
        point(0, 12, 211, TempoChange::Glide),
        point(1, 0, 180, TempoChange::Jump),
        point(1, 15, 64, TempoChange::Glide),
    ])
    .expect("valid points");
    song
}

/// The shaped song with a swell on its first track and a fade on its second.
pub(crate) fn curve_song() -> Song {
    let mut song = shaped_song();
    let point = |bar, step, percent| VolumePoint {
        at: SongPosition::new(bar, step),
        percent: Level::new(percent).expect("in range"),
    };
    let curves = [
        vec![point(0, 0, 10), point(0, 13, 100), point(1, 1, 35)],
        vec![point(0, 6, 100), point(1, 0, 0)],
    ];
    let tracks: Vec<_> = song.tracks().map(|(id, _)| id).collect();
    for (track, curve) in tracks.into_iter().zip(curves) {
        song.set_volume_curve(track, curve).expect("valid points");
    }
    song
}

/// Four bars that use everything at once, humanized: strings held over bar lines with a swell, a
/// piano with a pedal per bar, a flute tied into the next bar, a guitar that rings, and a tempo
/// that slows down and returns before the loop of the last three bars closes.
pub(crate) fn everything_song() -> Song {
    let mut song = Song::new("Everything");
    song.set_timing(TimeSettings {
        bpm: Bpm::new(140).expect("in range"),
        swing: Swing::new(15).expect("in range"),
        ..TimeSettings::default()
    })
    .expect("empty song accepts any timing");
    let mut strings = Instrument::new("Strings", Voice::Sawtooth);
    strings.envelope.attack = ms(300);
    strings.envelope.release = ms(400);
    let piano = Instrument::new("Piano", Voice::Modal(ModalVoice::new(ModalModel::Piano)));
    let flute = Instrument::new("Flute", Voice::Flute(FluteVoice::default()));
    let mut guitar = Instrument::new("Guitar", Voice::Modal(ModalVoice::new(ModalModel::Guitar)));
    guitar.let_ring = true;
    let chord = vec![note("E4", 0, 2), note("G4", 2, 2), note("B4", 4, 2)];
    let parts = [
        (
            strings,
            vec![(0, vec![note("E3", 0, 40), note("G3", 8, 56)])],
        ),
        (piano, (0..4).map(|bar| (bar, chord.clone())).collect()),
        (
            flute,
            vec![(1, vec![note("B5", 8, 16)]), (2, vec![note("G5", 8, 24)])],
        ),
        (
            guitar,
            vec![(0, vec![note("E2", 0, 2)]), (2, vec![note("B2", 0, 2)])],
        ),
    ];
    for (mut instrument, bars) in parts {
        instrument.reverb_send = ReverbSend::new(30).expect("in range");
        instrument.humanize = Humanize {
            pitch: HumanizePitch::new(5).expect("in range"),
            volume: HumanizeVolume::new(15).expect("in range"),
            timing: HumanizeTiming::new(12).expect("in range"),
        };
        let name = instrument.name.clone();
        let id = song.add_instrument(instrument).expect("room");
        let track = song.add_track(TrackSettings::new(name)).expect("room");
        for (bar, notes) in bars {
            let mut pattern = Pattern::new("Part", id);
            pattern.set_notes(notes).expect("valid notes");
            let pedal = PedalSpan::new(0, 16).expect("not empty");
            pattern.set_pedal(vec![pedal]).expect("no overlap");
            let pattern = song.add_pattern(pattern).expect("valid pattern");
            song.place_clip(track, bar, pattern).expect("valid clip");
        }
    }
    change_over_time(&mut song);
    song.set_loop_range(Some(LoopRange::new(1, 4).expect("ordered")));
    song
}

/// The tempo changes of [`everything_song`] and the swell of its first track.
fn change_over_time(song: &mut Song) {
    let point = |bar, step, bpm, change| TempoPoint {
        at: SongPosition::new(bar, step),
        bpm: Bpm::new(bpm).expect("in range"),
        change,
    };
    song.set_tempo_points(vec![
        point(2, 0, 140, TempoChange::Jump),
        point(3, 8, 97, TempoChange::Glide),
        point(4, 0, 140, TempoChange::Jump),
    ])
    .expect("valid points");
    let swell = [(1, 0, 30), (2, 8, 100), (4, 0, 45)].map(|(bar, step, percent)| VolumePoint {
        at: SongPosition::new(bar, step),
        percent: Level::new(percent).expect("in range"),
    });
    let strings = song.tracks().next().expect("has tracks").0;
    song.set_volume_curve(strings, swell.to_vec())
        .expect("valid points");
}

/// FNV-1a hash of the samples quantized to 16 bits, exactly as a WAV export would store them.
pub(crate) fn audio_hash(samples: &[f32]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    samples
        .iter()
        .flat_map(|sample| quantize(*sample).to_le_bytes())
        .fold(OFFSET, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(PRIME)
        })
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "the value is clamped to the i16 range first"
)]
fn quantize(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

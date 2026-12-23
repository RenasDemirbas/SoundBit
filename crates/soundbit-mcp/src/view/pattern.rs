//! Pattern views, including a tracker-style grid.

use std::fmt::Write;

use serde_json::{Value, json};
use soundbit_app::model::{Pattern, PatternId, PedalSpan, Song};

/// Width of one grid cell: the longest note name ("C#-1") plus a space.
const CELL: usize = 5;

/// Full details of a pattern, or `null` if it does not exist.
pub(crate) fn pattern_view(song: &Song, id: PatternId) -> Value {
    let Some(pattern) = song.pattern(id) else {
        return Value::Null;
    };
    let steps_per_bar = song.timing().steps_per_bar();
    let instrument = song.instrument(pattern.instrument).map(|i| i.name.as_str());
    let notes: Vec<Value> = pattern
        .notes()
        .iter()
        .map(|note| {
            json!({
                "note": note.pitch.to_string(),
                "start": note.start,
                "length": note.length.get(),
                "velocity": note.velocity.get(),
            })
        })
        .collect();
    let placed_at: Vec<Value> = song
        .tracks()
        .flat_map(|(track_id, track)| {
            track
                .clips()
                .filter(move |&(_, placed)| placed == id)
                .map(move |(bar, _)| json!({"track_id": track_id.get(), "bar": bar}))
        })
        .collect();
    json!({
        "id": id.get(),
        "name": pattern.name,
        "instrument": {"id": pattern.instrument.get(), "name": instrument},
        "steps_per_bar": steps_per_bar,
        "notes": notes,
        "pedal": pattern.pedal().iter().map(|span| json!({
            "start": span.start, "length": span.length.get(),
        })).collect::<Vec<_>>(),
        "grid": tracker_grid(pattern, steps_per_bar),
        "placed_at": placed_at,
    })
}

/// One row per step. Each column is a voice lane: a note name where a note starts, `|` while
/// it is held, `.` when silent. Chords use several lanes. Patterns with a pedal get another
/// column for it. If notes are held past the bar, a last row `>>` shows for how many steps.
pub(crate) fn tracker_grid(pattern: &Pattern, steps_per_bar: u16) -> String {
    // Greedily assign each note to the first lane that is free at its start.
    let mut lane_ends: Vec<u32> = Vec::new();
    let mut placed = Vec::with_capacity(pattern.notes().len());
    for note in pattern.notes() {
        let start = u32::from(note.start);
        let lane = lane_ends
            .iter()
            .position(|&end| end <= start)
            .unwrap_or(lane_ends.len());
        if lane == lane_ends.len() {
            lane_ends.push(0);
        }
        lane_ends[lane] = note.end();
        placed.push((lane, note));
    }

    let lanes = lane_ends.len().max(1);
    let mut grid = String::new();
    if !pattern.pedal().is_empty() {
        let _ = writeln!(grid, "   {:width$}ped", "", width = lanes * CELL);
    }
    for step in 0..steps_per_bar {
        let mut cells = vec![".".to_owned(); lanes];
        for (lane, note) in &placed {
            if note.start == step {
                cells[*lane] = note.pitch.to_string();
            } else if u32::from(note.start) < u32::from(step) && u32::from(step) < note.end() {
                "|".clone_into(&mut cells[*lane]);
            }
        }
        if !pattern.pedal().is_empty() {
            cells.push(pedal_mark(pattern, step).to_owned());
        }
        write_row(&mut grid, &format!("{step:02}"), &cells);
    }
    if pattern.end_step() > u32::from(steps_per_bar) {
        let mut cells = vec![".".to_owned(); lanes];
        for (lane, note) in placed {
            let past = note.end().saturating_sub(u32::from(steps_per_bar));
            if past > 0 {
                cells[lane] = format!("+{past}");
            }
        }
        write_row(&mut grid, ">>", &cells);
    }
    grid
}

fn write_row(grid: &mut String, label: &str, cells: &[String]) {
    let _ = write!(grid, "{label} ");
    for cell in cells {
        let _ = write!(grid, "{cell:<CELL$}");
    }
    grid.truncate(grid.trim_end().len());
    grid.push('\n');
}

fn pedal_mark(pattern: &Pattern, step: u16) -> &'static str {
    let down = |span: &&PedalSpan| span.start <= step && u32::from(step) < span.end();
    match pattern.pedal().iter().find(down) {
        Some(span) if span.start == step => "*",
        Some(_) => "|",
        None => ".",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soundbit_app::model::{InstrumentId, Note};

    fn note(name: &str, start: u16, length: u16) -> Note {
        Note::new(name.parse().expect("valid"), start, length).expect("valid")
    }

    #[test]
    fn grid_shows_starts_holds_and_chords() {
        let mut pattern = Pattern::new("p", InstrumentId::new(1));
        pattern
            .set_notes(vec![note("C4", 0, 2), note("E4", 0, 1), note("G4", 2, 1)])
            .expect("valid");
        let grid = tracker_grid(&pattern, 4);
        assert_eq!(grid, "00 C4   E4\n01 |    .\n02 G4   .\n03 .    .\n");
    }

    #[test]
    fn grid_shows_how_far_notes_are_held() {
        let mut pattern = Pattern::new("p", InstrumentId::new(1));
        pattern
            .set_notes(vec![note("C4", 0, 1), note("E4", 1, 9)])
            .expect("valid");
        let grid = tracker_grid(&pattern, 2);
        assert_eq!(grid, "00 C4\n01 E4\n>> +8\n");
    }

    #[test]
    fn grid_shows_the_pedal() {
        let mut pattern = Pattern::new("p", InstrumentId::new(1));
        pattern
            .set_notes(vec![note("C4", 0, 1), note("E4", 0, 1)])
            .expect("valid");
        let span = |start, length| PedalSpan::new(start, length).expect("valid");
        pattern
            .set_pedal(vec![span(0, 2), span(2, 1)])
            .expect("no overlap");
        let grid = tracker_grid(&pattern, 4);
        let rows: Vec<_> = grid.lines().collect();
        assert_eq!(rows[0].find("ped"), rows[1].find('*'));
        assert_eq!(rows[1], "00 C4   E4   *");
        assert_eq!(
            rows[2..],
            ["01 .    .    |", "02 .    .    *", "03 .    .    ."]
        );
    }

    #[test]
    fn empty_pattern_has_one_silent_lane() {
        let pattern = Pattern::new("p", InstrumentId::new(1));
        assert_eq!(tracker_grid(&pattern, 2), "00 .\n01 .\n");
    }
}

//! `soundbit measure`: loudness of the mix and every track, per section.

use std::ops::Range;
use std::path::Path;

use soundbit_app::{Levels, Loudness, Session};

pub(crate) fn run(input: &Path, bars: &[Range<u16>]) -> anyhow::Result<()> {
    let session = Session::open(input)?;
    let measured = session.measure(bars)?;
    println!("Loudness in LUFS, peak in dBFS, share of the time in which it sounds.");
    print_part(
        "Whole song",
        &session,
        |levels| Some(levels.song),
        &measured,
    );
    for (index, bars) in measured.sections.iter().enumerate() {
        let title = format!("Bars {}-{}", bars.start, bars.end);
        let pick = |levels: &Levels| levels.sections.get(index).copied();
        print_part(&title, &session, pick, &measured);
    }
    Ok(())
}

fn print_part(
    title: &str,
    session: &Session,
    pick: impl Fn(&Levels) -> Option<Loudness>,
    measured: &soundbit_app::Measurement,
) {
    println!("\n{title}");
    print_row("Mix", pick(&measured.mix));
    for (id, levels) in &measured.tracks {
        let track = session.song().track(*id);
        let name = track.map_or("", |track| track.settings().name.as_str());
        print_row(name, pick(levels));
    }
}

fn print_row(name: &str, level: Option<Loudness>) {
    let decibels = |value: Option<f64>| {
        value.map_or_else(|| "silent".to_owned(), |value| format!("{value:.1}"))
    };
    let Some(level) = level else { return };
    println!(
        "  {name:<24} {:>7} {:>7} {:>5.0} %",
        decibels(level.lufs),
        decibels(level.peak_dbfs()),
        100.0 * level.sounding
    );
}

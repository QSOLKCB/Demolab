//! Four 16-step lanes inspired by Circuit Overdrive. All onsets derive
//! from the absolute step so fractional samples never accumulate as drift.
use crate::model::{Event, Instrument::*, Sound, Source, Style};

pub(crate) fn sequence(sound: &Sound, at: u32, seed: u32, out: &mut Vec<Event>) -> u32 {
    let Sound::Music {
        style,
        bpm,
        bars,
        root,
        parts,
        lead,
    } = sound
    else {
        unreachable!()
    };
    let (bpm, bars, root, parts) = (*bpm, *bars, *root, *parts);
    let frame = |step: u32| step * 720_000 / bpm;
    let mut melody = crate::dsp::Stream(seed ^ 2587);
    let mut chord = crate::dsp::Stream(seed ^ 997);
    let mut rhythm = crate::dsp::Stream(seed ^ 5811);
    let motif: [u32; 8] = std::array::from_fn(|_| [0, 3, 5, 7, 10, 12][melody.pick(6)]);
    let progression = [root, root + [3, 5, 8][chord.pick(3)], root - 2, root];
    let soft = matches!(style, Style::Drift);
    let disco = matches!(style, Style::Disco);
    let instrument = match style {
        Style::Demoscene => Pulse,
        Style::Industrial => Pluck,
        Style::Disco => Pluck,
        Style::Drift => Pad,
    };
    for bar in 0..bars {
        let degree = progression[(bar % 4) as usize];
        let broken = bar % 4 == 2;
        for step in 0..16 {
            let pos = bar * 16 + step;
            let start = frame(pos);
            let mut add = |mask, instrument, midi, duration: u32| {
                if parts & mask != 0 {
                    out.push(Event {
                        at: at + start,
                        frames: frame((pos + duration).min(bars * 16)) - start,
                        source: Source::Note { instrument, midi },
                    });
                }
            };
            if step % 4 == 0 || (!soft && !broken && step % 8 == 6) {
                add(
                    1,
                    Bass,
                    degree
                        + if step == 8 {
                            7
                        } else if step % 4 != 0 {
                            12
                        } else {
                            0
                        },
                    if soft { 4 } else { 2 },
                );
            }
            if let Some(notes) = lead {
                if let Some(m) = notes[step as usize] {
                    add(2, instrument, m, 2);
                }
            } else if (step % 2 == 0 && !broken && step != 6) || (broken && step == 6) {
                let index = ((step / 2 + if bar % 4 == 1 { 2 } else { 0 }) % 8) as usize;
                let offset = if bar % 4 == 3 && step == 14 {
                    0
                } else {
                    motif[index]
                };
                add(
                    2,
                    instrument,
                    degree + 24 + offset,
                    if soft { 3 } else { 2 },
                );
            }
            if (!broken || step >= 8) && (!soft || step % 2 == 0) {
                let arp = [0, 7, 3, 12, 7, 15, 12, 19][((step + 2 * bar) % 8) as usize];
                add(4, Arp, degree + 12 + arp, 1);
            }
            let extra = rhythm.pick(8) == 0;
            if bar % 4 == 3 && step >= 12 {
                if step % 2 == 0 {
                    add(8, Snare, 38, 1)
                } else {
                    add(8, Hat, 42, 1)
                }
            } else {
                if step % 8 == 0 || (disco && step % 4 == 0) {
                    add(8, Kick, 36, 2)
                }
                if step % 8 == 4 {
                    add(8, Snare, 38, 1)
                }
                if step % 4 == 2 || (!soft && step % 2 == 1 && (disco || extra)) {
                    add(8, Hat, 42, 1)
                }
            }
        }
    }
    frame(bars * 16)
}

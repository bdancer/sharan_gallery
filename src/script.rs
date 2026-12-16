//! Fingers for tests and pictures of the app: `--do "tap 60 300; wait 400; shot viewer.ppm"`. Places are in units (387
//! across the screen), times in milliseconds.
//!
//!   wait MS                     tap X Y                    twice X Y
//!   hold X Y                    rests until the photo is marked
//!   mark X Y X Y                rests, then moves over others in 400 ms
//!   drag X Y X Y MS             lets go while moving
//!   press X Y                   a finger that stays, until `lift X Y`
//!   pinch X Y FROM TO MS        two fingers around a point, so far apart
//!   turn N                      as if the phone was held like this: 0 upright, 1 its left side up, 3 its right side up
//!   shot FILE.ppm               the next frame, exactly as the screen gets it
//!   measure                     times of all frames from now on, printed at the end
//!   pace NAME                   the time between frames from here to the next `pace`, into the log
//!   say TEXT                    into the log
//!   close
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;
use ui::sys::now;
use ui::{Phase, Touch};

#[derive(Debug)]
pub enum Act {
    Touch(Touch),
    Turn(usize),
    Shot(PathBuf),
    Measure,
    Pace(String),
    Say(String),
    Close,
}
/// After so many milliseconds, perhaps nothing.
type Step = (u64, Option<Act>);

fn finger(id: i32, phase: Phase, x: f32, y: f32) -> Option<Act> {
    Some(Act::Touch(Touch { id, phase, x, y, at: 0 }))
}
/// From one place to another, 8 ms a step.
fn way(from: (f32, f32), to: (f32, f32), ms: f32) -> impl Iterator<Item = (f32, f32)> {
    let count = (ms / 8.0).max(1.0) as usize;
    (1..=count).map(move |i| {
        let k = i as f32 / count as f32;
        (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k)
    })
}
fn parse(text: &str) -> Result<Vec<Step>, String> {
    use Phase::*;
    let mut steps: Vec<Step> = vec![];
    for line in text.split(';').map(str::trim).filter(|l| !l.is_empty()) {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let n: Vec<f32> = rest.split_whitespace().filter_map(|v| v.parse().ok()).collect();
        let tap = |x, y| [(0, finger(0, Down, x, y)), (40, finger(0, Up, x, y)), (60, None)];
        match (word, n.as_slice()) {
            ("wait", [ms]) => steps.push((*ms as u64, None)),
            ("tap", &[x, y]) => steps.extend(tap(x, y)),
            ("twice", &[x, y]) => steps.extend(tap(x, y).into_iter().chain(tap(x, y))),
            ("press", &[x, y]) => steps.push((0, finger(0, Down, x, y))),
            ("lift", &[x, y]) => steps.push((0, finger(0, Up, x, y))),
            ("hold", &[x, y]) => steps.extend([(0, finger(0, Down, x, y)), (520, finger(0, Up, x, y))]),
            ("mark", &[x, y, x2, y2]) => {
                steps.extend([(0, finger(0, Down, x, y)), (500, None)]);
                steps.extend(way((x, y), (x2, y2), 400.0).map(|p| (8, finger(0, Move, p.0, p.1))));
                steps.push((8, finger(0, Up, x2, y2)));
            }
            ("drag", &[x, y, x2, y2, ms]) => {
                steps.push((0, finger(0, Down, x, y)));
                steps.extend(way((x, y), (x2, y2), ms).map(|p| (8, finger(0, Move, p.0, p.1))));
                steps.push((1, finger(0, Up, x2, y2)));
            }
            ("pinch", &[x, y, from, to, ms]) => {
                let y = |id: i32, d: f32| y + if id == 0 { -d / 2.0 } else { d / 2.0 };
                steps.extend([0, 1].map(|id| (0, finger(id, Down, x, y(id, from)))));
                for (d, _) in way((from, 0.0), (to, 0.0), ms) {
                    steps.extend([0, 1].map(|id| (8 * id as u64, finger(id, Move, x, y(id, d)))));
                }
                steps.extend([0, 1].map(|id| (70, finger(id, Up, x, y(id, to)))));
            }
            ("turn", &[by]) if [0.0, 1.0, 3.0].contains(&by) => steps.push((0, Some(Act::Turn(by as usize)))),
            ("shot", _) if !rest.is_empty() => steps.extend([(0, Some(Act::Shot(rest.into()))), (150, None)]),
            ("measure", _) => steps.push((0, Some(Act::Measure))),
            ("pace", _) => steps.push((0, Some(Act::Pace(rest.into())))),
            ("say", _) => steps.push((0, Some(Act::Say(rest.into())))),
            ("close", _) => steps.push((0, Some(Act::Close))),
            _ => return Err(format!("{line}? See the top of gallery/src/script.rs")),
        }
    }
    Ok(steps)
}
/// Plays them on a thread of its own, so that the app sleeps between them as it does for real fingers.
pub fn play(text: &str) -> Result<Receiver<Act>, String> {
    let steps = parse(text)?;
    let (tell, acts) = channel();
    std::thread::spawn(move || {
        for (ms, act) in steps {
            std::thread::sleep(Duration::from_millis(ms));
            let act = match act {
                None => continue,
                Some(Act::Touch(t)) => Act::Touch(Touch { at: now(), ..t }),
                Some(a) => a,
            };
            if tell.send(act).is_err() {
                return;
            }
            ui::wake();
        }
    });
    Ok(acts)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steps() {
        let s = parse("tap 10 20; drag 0 0 80 0 80; shot a b.ppm;close").unwrap();
        assert_eq!(s.iter().filter(|s| matches!(s.1, Some(Act::Touch(_)))).count(), 2 + 12);
        assert!(matches!(&s[s.len() - 3].1, Some(Act::Shot(p)) if p == &PathBuf::from("a b.ppm")));
        assert!(parse("tap 10").is_err() && parse("jump").is_err() && parse("turn 2").is_err());
    }
}

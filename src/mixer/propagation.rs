//! Map emission frames to monotonically increasing ear arrival times.
//! Positions and times are Q12 cm and Q12 frames, respectively.
use super::{bound, Low, Room, Spatial, Track, Q};
use crate::{Error, Result, RATE};
use serde::{Deserialize, Serialize};

const UNIT: i64 = 4096;
const SPEED: i64 = 34300;
const EAR: i64 = 10 * UNIT;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Facing {
    #[default]
    Front,
    Right,
    Back,
    Left,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Acoustics {
    pub y_cm: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_y_cm: Option<i32>,
    pub listener_cm: [i32; 3],
    pub facing: Facing,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_occlusion: Option<u32>,
    pub reflections: u32,
}

#[derive(Debug, Serialize)]
pub(crate) struct Arrival {
    first_frame_lr: [u32; 2],
    direct_end_exclusive_lr: [u32; 2],
    reflection_offsets: [u32; 2],
    pub end_exclusive: u32,
}

fn length([x, y, z]: [i64; 3]) -> i64 {
    (x * x + y * y + z * z).isqrt()
}

fn delays([x, y, z]: [i64; 3]) -> [i64; 2] {
    [-EAR, EAR].map(|ear| length([x - ear, y, z]) * i64::from(RATE) / SPEED)
}

impl Acoustics {
    fn path(self, s: Spatial) -> [[i64; 3]; 2] {
        let [ex, ez] = s.to.unwrap_or([s.x_cm, s.z_cm]);
        let [lx, ly, lz] = self.listener_cm;
        [
            [s.x_cm, self.y_cm, s.z_cm],
            [ex, self.to_y_cm.unwrap_or(self.y_cm), ez],
        ]
        .map(|[x, y, z]| {
            let [x, y, z] = [x - lx, y - ly, z - lz].map(|v| i64::from(v) * UNIT);
            match self.facing {
                Facing::Front => [x, y, z],
                Facing::Right => [-z, y, x],
                Facing::Back => [-x, y, -z],
                Facing::Left => [z, y, -x],
            }
        })
    }

    // Distance to each ear along a straight line is convex. The greatest
    // closing speed is at emission start. Bound both ears using Q12 cm.
    pub(crate) fn pitch_scale(self, s: Spatial, n: u32) -> u32 {
        let [a, b] = self.path(s);
        let mut scale = 65536;
        for ear in [-EAR, EAR] {
            let relative = [a[0] - ear, a[1], a[2]];
            let closing: i64 = (0..3).map(|i| relative[i] * (a[i] - b[i])).sum();
            if closing <= 0 {
                continue;
            }
            // Called only after validating speed <= c/4.
            // Both sides of the ratio must carry two factors of UNIT:
            // closing is a dot product of two fixed-point vectors.
            let travel = i128::from(length(relative))
                * i128::from(UNIT)
                * i128::from(n - 1)
                * i128::from(SPEED);
            let remaining = travel - i128::from(closing) * i128::from(RATE);
            scale = scale.max(((travel * 65536 + remaining - 1) / remaining) as u32);
        }
        scale
    }

    pub(crate) fn plan(
        self,
        s: Spatial,
        at: u32,
        n: u32,
        room: Room,
        path: &str,
    ) -> Result<Arrival> {
        let p = format!("{path}.spatial.acoustics");
        let check = |key: &str, v: i32| bound(&format!("{p}.{key}"), v, -10000, 10000);
        check("y_cm", self.y_cm)?;
        if let Some(y) = self.to_y_cm {
            check("to_y_cm", y)?;
        }
        for (i, v) in self.listener_cm.into_iter().enumerate() {
            check(&format!("listener_cm[{i}]"), v)?;
        }
        bound(&format!("{p}.reflections"), self.reflections, 0, 100)?;
        bound(
            &format!("{p}.end_occlusion"),
            self.end_occlusion.unwrap_or(0),
            0,
            100,
        )?;
        let [a, b] = self.path(s);
        // At <= c/4 even the fastest approach takes >= 0.75 output frames
        // per input frame (apart from sub-frame coordinate quantization).
        let squared: i128 = (0..3)
            .map(|i| i128::from((b[i] - a[i]) / UNIT).pow(2))
            .sum();
        if squared * i128::from(RATE).pow(2)
            > (i128::from(n.saturating_sub(1)) * i128::from(SPEED / 4)).pow(2)
        {
            return Err(Error::new(
                "range",
                p,
                "motion exceeds 8575 cm/s, shorten the path or lengthen the cue",
            ));
        }
        let first_frame_lr = delays(a).map(|d| at + (d / UNIT) as u32);
        let direct_end_exclusive_lr = delays(b).map(|d| at + n + ((d + UNIT - 1) / UNIT) as u32);
        let reflection_offsets = if self.reflections > 0 {
            [room.size_ms * 12, room.size_ms * 30]
        } else {
            [0, 0]
        };
        Ok(Arrival {
            first_frame_lr,
            direct_end_exclusive_lr,
            reflection_offsets,
            end_exclusive: direct_end_exclusive_lr[0].max(direct_end_exclusive_lr[1])
                + reflection_offsets[1],
        })
    }

    pub(super) fn place(self, track: &Track, s: Spatial, room: Room, src: &[i32], dst: &mut [i32]) {
        let [a, b] = self.path(s);
        let offsets = track.arrival.as_ref().unwrap().reflection_offsets;
        let n = i64::from(track.frames);
        let mut ears = [Ear::default(), Ear::default()];
        let start = track.at as usize * 2;
        let dst = &mut dst[start..];
        let block = i64::from(s.occlusion) * UNIT;
        let end = i64::from(self.end_occlusion.unwrap_or(s.occlusion)) * UNIT;
        for t in 0..n {
            let lerp = |v: i64, w: i64| v + (w - v) * t / (n - 1).max(1);
            let pos = std::array::from_fn(|i| lerp(a[i], b[i]));
            let dist = length(pos);
            let side = pos[0] * UNIT / dist.max(EAR);
            let rear = (-pos[2]).max(0) * UNIT / dist.max(EAR);
            let occlusion = lerp(block, end);
            let shade = (9 * occlusion + 400 * rear).min(980 * UNIT);
            let pole = Q * (1000 * UNIT - shade) / (1000 * UNIT);
            for (ch, delay) in delays(pos).into_iter().enumerate() {
                let ear = &mut ears[ch];
                let far = if ch == 0 { side } else { -side }.max(0);
                let sample = i64::from(src[start + 2 * t as usize + ch]);
                let v = ear.low.tick(sample, pole) * (2 * UNIT - far) / (2 * UNIT);
                let v = v * (200 * UNIT - occlusion) / (2 * dist.max(100 * UNIT));
                let arrival = t * UNIT + delay;
                if t == 0 {
                    ear.time = arrival - UNIT;
                }
                if self.reflections > 0 {
                    let filtered = ear
                        .damping
                        .tick(v, Q * (110 - i64::from(room.damping)) / 110);
                    ear.echo = filtered * i64::from(self.reflections) / 100;
                }
                ear.emit(arrival, v, ch, offsets, dst);
            }
        }
        // Interpolate the fractional last sample back to silence.
        for (ch, ear) in ears.iter_mut().enumerate() {
            if ear.time % UNIT != 0 {
                ear.echo = 0;
                ear.emit(ear.time + UNIT, 0, ch, offsets, dst);
            }
        }
    }
}

#[derive(Default)]
struct Ear {
    low: Low,
    damping: Low,
    time: i64,
    direct: i64,
    echo: i64,
    previous_echo: i64,
}

impl Ear {
    fn emit(&mut self, time: i64, direct: i64, ch: usize, offsets: [u32; 2], dst: &mut [i32]) {
        debug_assert!(time > self.time);
        // Output all integral arrival frames in (previous, current].
        for i in self.time.div_euclid(UNIT) + 1..=time / UNIT {
            let blend = |a: i64, b: i64| {
                (a * (time - i * UNIT) + b * (i * UNIT - self.time)) / (time - self.time)
            };
            let j = 2 * i as usize;
            dst[j + ch] += blend(self.direct, direct) as i32;
            if offsets[0] != 0 {
                let tap = blend(self.previous_echo, self.echo);
                dst[j + 2 * offsets[0] as usize + 1 - ch] += (tap / 3) as i32;
                dst[j + 2 * offsets[1] as usize + ch] += (tap / 5) as i32;
            }
        }
        self.time = time;
        self.direct = direct;
        self.previous_echo = self.echo;
    }
}

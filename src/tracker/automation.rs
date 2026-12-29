//! Pattern rows are local, but time comes from the absolute arrangement clock.
use super::{bad, bounds, Pattern};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Parameter {
    Gain,
    Pan,
    CutoffHz,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Linear,
    Hold,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keyframe {
    pub row: u32,
    pub value: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Automation {
    pub instrument: String,
    pub parameter: Parameter,
    #[serde(default)]
    pub shape: Shape,
    pub points: Vec<Keyframe>,
}

#[derive(Debug, Serialize)]
struct Target {
    at: u32,
    value: i32,
}

#[derive(Debug, Serialize)]
pub(super) struct Curve {
    instrument: String,
    parameter: Parameter,
    shape: Shape,
    points: Vec<Target>,
}

impl Pattern {
    pub(super) fn validate_curves(&self, ids: &BTreeSet<&String>, path: &str) -> Result<()> {
        let mut seen = BTreeSet::new();
        for (i, c) in self.automation.iter().enumerate() {
            let p = format!("{path}.automation[{i}]");
            if !ids.contains(&c.instrument) || !seen.insert((&c.instrument, c.parameter)) {
                return Err(bad(
                    &p,
                    "expected one curve per known instrument and parameter",
                ));
            }
            if c.points.is_empty() || c.points.len() > 65 {
                return Err(bad(&p, "expected 1–65 points"));
            }
            let range = match c.parameter {
                Parameter::Gain => 0..=100,
                Parameter::Pan => -100..=100,
                Parameter::CutoffHz => 20..=20000,
            };
            let mut prev = None;
            for (j, k) in c.points.iter().enumerate() {
                let key = format!("{p}.points[{j}]");
                bounds(k.row, 0, self.rows, &format!("{key}.row"))?;
                if prev.is_some_and(|r| k.row <= r) {
                    return Err(bad(&key, "rows must strictly increase"));
                }
                if !range.contains(&k.value) {
                    return Err(bad(&format!("{key}.value"), "outside automation range"));
                }
                prev = Some(k.row);
            }
        }
        Ok(())
    }
    pub(super) fn curves(
        &self,
        at: impl Fn(u32) -> u32,
        budget: &mut usize,
        path: &str,
    ) -> Result<Vec<Curve>> {
        self.automation
            .iter()
            .map(|c| {
                *budget = budget
                    .checked_sub(c.points.len())
                    .ok_or_else(|| bad(path, "over 4096 expanded automation points per tracker"))?;
                Ok(Curve {
                    instrument: c.instrument.clone(),
                    parameter: c.parameter,
                    shape: c.shape,
                    points: c
                        .points
                        .iter()
                        .map(|k| Target {
                            at: at(k.row),
                            value: k.value,
                        })
                        .collect(),
                })
            })
            .collect()
    }
}

pub(super) const Q: i64 = 65536;
pub(super) struct Cursor<'a> {
    points: &'a [Target],
    shape: Shape,
}
impl<'a> Cursor<'a> {
    pub(super) fn new(curves: &'a [Curve], id: &str, parameter: Parameter) -> Option<Self> {
        let c = curves
            .iter()
            .find(|c| c.instrument == id && c.parameter == parameter)?;
        Some(Self {
            points: &c.points,
            shape: c.shape,
        })
    }
    // Render calls this in increasing frame order. Hold both outer values.
    pub(super) fn value(&mut self, at: u32) -> i64 {
        while self.points.len() > 1 && self.points[1].at <= at {
            self.points = &self.points[1..];
        }
        let a = &self.points[0];
        let base = i64::from(a.value) * Q;
        if at <= a.at || self.points.len() == 1 || matches!(self.shape, Shape::Hold) {
            return base;
        }
        let b = &self.points[1];
        base + i64::from(b.value - a.value) * Q * i64::from(at - a.at) / i64::from(b.at - a.at)
    }
}

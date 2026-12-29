use demolab_core::*;
use serde_json::{json, Value};

fn tone(space: Value) -> Recipe {
    decode(&compact(
        &json!({"format":FORMAT,"name":"Propagation","cues":[{
            "id":"sine","spatial":space,"sound":{"kind":"noise","patch":"machinery",
            "duration_ms":1000,"layers":[{"id":"reference","hz":1000,"level":60,"source":"tone"}]}
        }]}),
    ))
    .unwrap()
}
fn render_mix(r: &Recipe) -> Audio {
    render(&plan(r).unwrap(), "mix").unwrap()
}
fn power(x: &[i16]) -> i64 {
    x.iter().map(|&v| i64::from(v).pow(2)).sum()
}

#[test]
fn doppler_agrees_with_radial_velocity() {
    // +/-34.3 m/s. Travel time changes by exactly 4800 frames over 47999 intervals.
    for (x, end) in [(3530, 100), (100, 3530), (100, 100)] {
        let r = tone(json!({"x_cm":x,"to":[end,0],"acoustics":{}}));
        let data = render_mix(&r);
        let samples = &data.samples;
        let crossings: Vec<_> = (6000..45000)
            .filter(|&i| samples[2 * i - 2] <= 0 && samples[2 * i] > 0)
            .collect();
        let hz = 48000.0 * (crossings.len() - 1) as f64
            / (crossings.last().unwrap() - crossings[0]) as f64;
        let expected = 1000.0 / (1.0 + f64::from(end - x) * 48000.0 / (34300.0 * 47999.0));
        assert!((hz - expected).abs() < 0.05, "{hz} vs {expected}");
    }
}

#[test]
fn integer_delay_echo_and_exact_frame_budget() {
    let mut r = tone(json!({"x_cm":333,"acoustics":{}}));
    r.cues[0].at = 17;
    let dry = render_mix(&r);
    assert_eq!(dry.samples.len() / 2, 17 + 48000 + 480);
    assert!(dry.samples.iter().step_by(2).take(497).all(|&v| v == 0));
    assert_ne!(dry.samples[2 * 497], 0);
    r.cues[0]
        .spatial
        .as_mut()
        .unwrap()
        .acoustics
        .as_mut()
        .unwrap()
        .reflections = 100;
    let wet = render_mix(&r);
    assert_eq!(wet.samples.len(), dry.samples.len() + 2 * 960);
    let first = dry.samples.iter().position(|v| *v != 0).unwrap() / 2;
    let diff = dry
        .samples
        .iter()
        .zip(&wet.samples)
        .position(|(a, b)| a != b)
        .unwrap()
        / 2;
    assert_eq!(diff, first + 384);
    assert!(power(&wet.samples[dry.samples.len()..]) > 0);
    r.frames = Some((wet.samples.len() / 2) as u32);
    assert!(plan(&r).is_ok());
    r.frames = Some(r.frames.unwrap() - 1);
    assert_eq!(plan(&r).unwrap_err().code, "overrun");
}

#[test]
fn mirror_rotated_listener_height_and_obstruction() {
    let a = render_mix(&tone(json!({"x_cm":-300,"z_cm":80,"to":[300,80],
        "acoustics":{"y_cm":-50,"to_y_cm":150,"reflections":60,"end_occlusion":80}})));
    let b = render_mix(&tone(json!({"x_cm":90,"z_cm":-280,"to":[90,320],
        "acoustics":{"listener_cm":[10,30,20],"facing":"right","y_cm":-20,
        "to_y_cm":180,"reflections":60,"end_occlusion":80}})));
    assert_eq!(a.samples.len(), b.samples.len());
    for (l, r) in a.samples.chunks_exact(2).zip(b.samples.chunks_exact(2)) {
        assert_eq!([l[0], l[1]], [r[1], r[0]]);
    }
    let centre = render_mix(&tone(json!({"z_cm":100,"acoustics":{}})));
    let high = render_mix(&tone(json!({"acoustics":{"y_cm":400}})));
    assert!(power(&high.samples) < power(&centre.samples) / 15);
    let blocked = render_mix(&tone(json!({"z_cm":100,"acoustics":{"end_occlusion":100}})));
    assert!(power(&blocked.samples[80000..]) < power(&blocked.samples[2000..18000]) / 2);
}

#[test]
fn invalid_paths_fail_before_rendering() {
    for space in [
        json!({"acoustics":{"reflections":101}}),
        json!({"acoustics":{"end_occlusion":101}}),
        json!({"acoustics":{"to_y_cm":10001}}),
        json!({"acoustics":{"listener_cm":[i32::MIN,0,0]}}),
        json!({"x_cm":-10000,"to":[10000,0],"acoustics":{}}),
        json!({"acoustics":{"to_y_cm":8575}}),
    ] {
        assert!(plan(&tone(space)).is_err());
    }
    let extreme = render_mix(&tone(json!({"x_cm":10000,"z_cm":-10000,
        "acoustics":{"y_cm":10000,"listener_cm":[-10000,-10000,10000],"reflections":100}})));
    assert!(extreme.samples.len() > 190000);
}

#[test]
fn thousand_bounded_paths_match_independent_travel_times() {
    let mut r:Recipe=decode(br#"{"format":"demolab.v1","name":"flight","cues":[{"id":"ping","sound":{"kind":"sfx","patch":"laser","duration_ms":20}}]}"#).unwrap();
    for seed in 0..1000 {
        let x = seed * 109 % 401 - 200;
        let y = seed * 17 % 401 - 200;
        let z = seed * 199 % 401 - 200;
        let end = [x + seed % 151 - 75, z + seed % 101 - 50];
        r.seed = seed as u32;
        r.cues[0].spatial = Some(Spatial {
            x_cm: x,
            z_cm: z,
            to: Some(end),
            occlusion: r.seed % 101,
            acoustics: Some(Acoustics {
                y_cm: y,
                to_y_cm: Some(y - 30),
                end_occlusion: Some(100 - r.seed % 101),
                ..Default::default()
            }),
        });
        let p = plan(&r).unwrap();
        let arrival = &serde_json::to_value(&p).unwrap()["tracks"][0]["arrival"];
        for (i, ear) in [-10, 10].into_iter().enumerate() {
            let delay = |x: i32, y: i32, z: i32| {
                f64::from((x - ear).pow(2) + y * y + z * z).sqrt() * 48000.0 / 34300.0
            };
            let start = arrival["first_frame_lr"][i].as_f64().unwrap();
            let last = arrival["direct_end_exclusive_lr"][i].as_f64().unwrap();
            assert!((start - delay(x, y, z)).abs() < 1.001);
            assert!((last - 960.0 - delay(end[0], y - 30, end[1])).abs() < 1.001);
        }
        let a = render(&p, "mix").unwrap();
        assert_eq!(a.samples.len(), p.frames() as usize * 2);
        assert_eq!(a.clipped, 0);
    }
}

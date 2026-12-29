use demolab_core::*;
use serde_json::{json, Value};

fn request(op: &str, recipe: &Recipe) -> Recipe {
    revise(recipe, op, None, None).unwrap()
}
fn wave(recipe: &Recipe) -> String {
    digest(&render(&plan(recipe).unwrap(), "mix").unwrap().wav())
}
fn change(recipe: &Recipe, value: Value) -> Result<Recipe> {
    revise(recipe, "curve", None, Some(&decode(&compact(&value))?))
}
fn note(recipe: &Recipe, value: Value) -> Result<Recipe> {
    let edit = json!({"cue":"signal","pattern":"series","row":0,"instrument":"bass","note":value});
    edit_cell(recipe, &decode(&compact(&edit))?)
}

#[test]
fn every_map_keeps_its_events_and_noise_on_handoff() {
    for mapping in [
        Mapping::Linear,
        Mapping::Quadratic,
        Mapping::Delta,
        Mapping::Rank,
    ] {
        let mut r = example("orbit").unwrap();
        r.seed = u32::MAX;
        r.cues[0].seed = 177;
        r.cues[0].at = 489;
        let Sound::Spectral(s) = &mut r.cues[0].sound else {
            unreachable!()
        };
        s.mapping = mapping;
        let frozen = freeze(&r).unwrap();
        let score = request("derive", &frozen);
        assert_eq!(wave(&score), wave(&r));
        assert_eq!(compact(&request("remap", &score)), compact(&frozen));
        assert_eq!(
            json!(plan(&score).unwrap())["tracks"][0]["events"],
            json!(plan(&r).unwrap())["tracks"][0]["events"]
        );
    }
}

#[test]
fn revisions_replay_and_undo_one_gesture_at_a_time() {
    let r = example("orbit").unwrap();
    let frozen = freeze(&r).unwrap();
    let one = change(
        &frozen,
        json!({"points":[{"row":0,"value":94},{"row":63,"value":-99}]}),
    )
    .unwrap();
    let two = change(
        &one,
        json!({"mapping":"rank","revision":"flight-2","values":[4,5,6,7]}),
    )
    .unwrap();
    assert_eq!(compact(&request("undo", &two)), compact(&one));
    assert_eq!(compact(&request("undo", &one)), compact(&r));
    let parent = report(&one, &plan(&one).unwrap())["lineage"][0]["source_sha256"].clone();
    assert_eq!(
        json!(two)["cues"][0]["sound"]["source"]["parent_sha256"],
        parent
    );
    let score = request("derive", &two);
    let cleared = note(&score, json!("off")).unwrap();
    let changed = note(&cleared, json!({"midi":55,"length":2,"velocity":39})).unwrap();
    let saved: Recipe = decode(&compact(&changed)).unwrap();
    assert_ne!(wave(&score), wave(&saved));
    assert_eq!(compact(&request("original", &saved)), compact(&frozen));
    assert_eq!(compact(&request("undo", &saved)), compact(&cleared));
    assert_eq!(compact(&request("undo", &cleared)), compact(&score));
    let check = report(&saved, &plan(&saved).unwrap());
    let info = &check["lineage"][0]["edition"];
    assert_eq!(info["curve_edits"], 2);
    assert_eq!(info["note_edits"], 2);
    assert_eq!(info["history_sha256"].as_str().unwrap().len(), 64);
    assert_eq!(info["score_sha256"].as_str().unwrap().len(), 64);
}

#[test]
fn reject_stale_provenance_and_invalid_gestures() {
    let r = example("orbit").unwrap();
    for e in [
        json!({}),
        json!({"points":[{"row":64,"value":3}]}),
        json!({"points":[{"row":1,"value":0},{"row":1,"value":2}]}),
        json!({"points":[{"row":0,"value":-1000001}]}),
        json!({"values":[1],"points":[{"row":0,"value":2}]}),
        json!({"values":[]}),
        json!({"values":[42],"rogue":true}),
    ] {
        assert!(change(&r, e).is_err());
    }
    let score = request(
        "derive",
        &change(&r, json!({"points":[{"row":0,"value":22}]})).unwrap(),
    );
    let scored = note(&score, json!({"midi":67,"length":1,"velocity":51})).unwrap();
    for (path, value) in [
        ("/origin/take/history/source/values/0", json!(6)),
        ("/origin/take/history/edits/0/points/0/value", json!(18)),
        ("/origin/take/frozen/notes/0/midi", json!(99)),
        ("/origin/edits/0/note/midi", json!(63)),
        ("/origin/edits/0/cue", json!("elsewhere")),
        ("/patterns/0/notes/0/velocity", json!(0)),
    ] {
        let mut v = json!(scored);
        *v["cues"][0]["sound"].pointer_mut(path).unwrap() = value;
        let bad: Recipe = decode(&compact(&v)).unwrap();
        assert!(plan(&bad).is_err(), "{path}");
        assert!(revise(&bad, "original", None, None).is_err());
    }
    assert!(note(&score, json!({"midi":31,"length":4})).is_err());
    assert!(revise(&score, "undo", None, None).is_err());
}

#[test]
fn one_cue_only_in_mixed_scenes() {
    let mut r = example("orbit").unwrap();
    let mut second = r.cues[0].clone();
    second.id = "other".into();
    second.at = 350000;
    r.cues.push(second);
    assert!(revise(&r, "derive", None, None).is_err());
    let score = revise(&r, "derive", Some("other"), None).unwrap();
    assert_eq!(compact(&r.cues[0]), compact(&score.cues[0]));
    assert_eq!(wave(&r), wave(&score));
    assert!(handle(&compact(&json!({"op":"check","cue":"signal","recipe":r}))).json["ok"] == false);
}

#[test]
fn undo_interpolation_keeps_pattern_automation() {
    let mut r = request("derive", &example("orbit").unwrap());
    let Sound::Tracker(t) = &mut r.cues[0].sound else {
        panic!()
    };
    let p = &mut t.patterns[0];
    p.automation.push(Automation {
        instrument: "bass".into(),
        parameter: Parameter::Gain,
        shape: Shape::Linear,
        points: vec![Keyframe { row: 0, value: 75 }],
    });
    let end = p
        .notes
        .iter()
        .filter(|n| n.instrument == "bass")
        .map(|n| n.row)
        .max()
        .unwrap();
    let filled = note(&r, json!({"interpolate":"velocity","end_row":end})).unwrap();
    assert_eq!(compact(&request("undo", &filled)), compact(&r));
}

use demolab_core::{agent::compile, compact, digest, handle, MAX_INPUT};
use serde_json::json;

const JOBS: &str = include_str!("../examples/bank.jsonl");

#[test]
fn batch_matches_individual_calls_and_preflight() {
    let dry = compile(JOBS, true).unwrap();
    assert!(dry.audio.is_empty());
    let run = compile(JOBS, false).unwrap();
    let mut offset = 0;
    for (i, line) in JOBS.lines().enumerate() {
        let one = handle(line.as_bytes());
        let job = &run.report["jobs"][i];
        for key in [
            "select",
            "frames",
            "events",
            "recipe_sha256",
            "plan_sha256",
            "peak",
            "clipped",
            "silent",
            "wav_sha256",
        ] {
            assert_eq!(job[key], one.json["result"][key]);
        }
        assert_eq!(job["plan_sha256"], dry.report["jobs"][i]["plan_sha256"]);
        assert_eq!(job["offset"], offset);
        assert_eq!(job["bytes"], one.wav.len());
        let end = offset + one.wav.len();
        assert_eq!(run.audio[offset..end], one.wav);
        offset = end;
    }
    assert_eq!(offset, run.audio.len());
    assert_eq!(run.report["frames"], 408096);
    let api = handle(&compact(&json!({"op":"batch","jsonl":JOBS})));
    assert_eq!(api.json["result"], run.report);
    assert_eq!(api.wav, run.audio);
}

#[test]
fn errors_do_not_claim_ids_or_poison_siblings() {
    let first = JOBS.lines().next().unwrap();
    let rows = [
        "{",
        r#"{"op":"batch","jsonl":"x"}"#,
        &first.replace("pickup", "broken"),
        first,
        &first.replace("confirm", "CONFIRM"),
        &first.replace("confirm", "other"),
        &first.replace("confirm", "../bad"),
        &first
            .replace("confirm", "silent")
            .replace("\"recipe\"", "\"select\":\"music\",\"recipe\""),
    ]
    .join("\r\n");
    let run = compile(&rows, false).unwrap();
    let jobs = &run.report["jobs"];
    assert_eq!(run.report["failed"], 5);
    assert_eq!(jobs[3]["line"], 4);
    assert_eq!(jobs[4]["error"]["code"], "duplicate");
    assert_eq!(jobs[5]["same_audio_as"], "confirm");
    assert_eq!(jobs[7]["silent"], true);
    assert_eq!(run.report["input_sha256"], digest(rows.as_bytes()));
    assert_eq!(compile(&rows, true).unwrap().report["failed"], 5);
    assert_eq!(compile(&rows, false).unwrap().report, run.report);
}

#[test]
fn budgets_are_inclusive_and_local_to_one_batch() {
    for jobs in ["".to_string(), "x\n".repeat(33), "x".repeat(MAX_INPUT + 1)] {
        assert!(compile(&jobs, true).is_err());
    }
    assert_eq!(
        compile(&"x\n".repeat(32), true).unwrap().report["failed"],
        32
    );
    let first = JOBS.lines().next().unwrap();
    let padded = first.to_owned() + &" ".repeat(MAX_INPUT - first.len());
    assert_eq!(compile(&padded, true).unwrap().report["failed"], 0);
    let long = first.replace("\"cues\"", "\"frames\":1440000,\"cues\"");
    let jobs = format!(
        "{long}\n{}\n{}",
        long.replace("confirm", "two"),
        first.replace("confirm", "three")
    );
    let report = compile(&jobs, true).unwrap().report;
    assert_eq!(report["frames"], 2880000);
    assert_eq!(report["jobs"][2]["error"]["code"], "budget");
    assert_eq!(compile(first, true).unwrap().report["failed"], 0);
}

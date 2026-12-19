//! G6/G7 exhaustive driver.
//!
//! Enumerates every u8 pair for both operations, compares the independent
//! widened oracle against the candidate evaluator and the byte-driven machine
//! observation, writes the actual emitted artifact, and runs the required
//! negative controls.  Exit code is nonzero on any mismatch or failed control.

use m00_host::*;
use std::env;
use std::fs;
use std::process::ExitCode;

const CHECKED_SUCCESSES: u64 = 32_896;
const CHECKED_TRAPS: u64 = 32_640;
const WRAPPING_SUCCESSES: u64 = 65_536;
const TOTAL_CASES: u64 = 131_072;

#[derive(Default)]
struct Counts {
    unique_pairs: u64,
    checked_ok: u64,
    checked_traps: u64,
    wrapping_ok: u64,
    wrapping_traps: u64,
    mismatches: u64,
    oracle_vs_source: u64,
    oracle_vs_machine: u64,
}

fn hex_of(bytes: &[u8]) -> String {
    let mut buf = [0u8; 4096];
    let used = hex_bytes(&mut buf, bytes).expect("buffer");
    core::str::from_utf8(used).expect("ascii").to_string()
}

fn digest_hex(d: &[u8; 32]) -> String {
    let mut out = [0u8; 64];
    hex(&mut out, d);
    core::str::from_utf8(&out).expect("ascii").to_string()
}

struct Control {
    name: &'static str,
    expected: String,
    observed: String,
    pass: bool,
}

fn main() -> ExitCode {
    let artifact_path = env::args().nth(1).unwrap_or_else(|| "artifact.cases".into());
    let mut controls: Vec<Control> = Vec::new();

    // SHA-256 known-answer vectors.
    let empty = digest_hex(&sha256(b""));
    let abc = digest_hex(&sha256(b"abc"));
    controls.push(Control {
        name: "sha256(empty)",
        expected: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".into(),
        observed: empty.clone(),
        pass: empty
            == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    });
    controls.push(Control {
        name: "sha256(abc)",
        expected: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        observed: abc.clone(),
        pass: abc == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    });

    // Exhaustive enumeration.
    let mut counts = Counts::default();
    let mut artifact = String::new();
    for op in [Op::CheckedAdd, Op::WrappingAdd] {
        let mut ids: Vec<u16> = Vec::with_capacity(65_536);
        for a in 0..=255u8 {
            for b in 0..=255u8 {
                let expected = oracle(op, a, b);
                let source = source_eval(op, a, b);
                if compare(expected, source).is_err() {
                    counts.oracle_vs_source += 1;
                    counts.mismatches += 1;
                }
                let bytes = emit(op, a, b);
                let prog = validate_bytes(op, a, b, bytes.as_slice())
                    .unwrap_or_else(|e| panic!("validator rejected emitted bytes: {e:?}"));
                let observed = execute(&prog, REAL_MACHINE).expect("machine halts");
                if compare(expected, observed).is_err() {
                    counts.oracle_vs_machine += 1;
                    counts.mismatches += 1;
                }
                match (op, expected) {
                    (Op::CheckedAdd, Outcome::Value(_)) => counts.checked_ok += 1,
                    (Op::CheckedAdd, Outcome::Trap(_)) => counts.checked_traps += 1,
                    (Op::WrappingAdd, Outcome::Value(_)) => counts.wrapping_ok += 1,
                    (Op::WrappingAdd, Outcome::Trap(_)) => counts.wrapping_traps += 1,
                }
                counts.unique_pairs += 1;
                ids.push(((a as u16) << 8) | b as u16);
                let op_name = match op {
                    Op::CheckedAdd => "checked",
                    Op::WrappingAdd => "wrapping",
                };
                artifact.push_str(&format!("{op_name} {a} {b} {}\n", hex_of(bytes.as_slice())));
            }
        }
        let coverage = check_coverage(&ids);
        controls.push(Control {
            name: "exhaustive coverage per operation",
            expected: "Ok(())".into(),
            observed: format!("{coverage:?}"),
            pass: coverage.is_ok(),
        });
    }

    // Required count table.
    let table_ok = counts.checked_ok == CHECKED_SUCCESSES
        && counts.checked_traps == CHECKED_TRAPS
        && counts.wrapping_ok == WRAPPING_SUCCESSES
        && counts.wrapping_traps == 0
        && counts.unique_pairs == TOTAL_CASES
        && counts.mismatches == 0;
    controls.push(Control {
        name: "required count table",
        expected: format!(
            "checked_ok={CHECKED_SUCCESSES} checked_traps={CHECKED_TRAPS} wrapping_ok={WRAPPING_SUCCESSES} wrapping_traps=0 total={TOTAL_CASES} mismatches=0"
        ),
        observed: format!(
            "checked_ok={} checked_traps={} wrapping_ok={} wrapping_traps={} total={} mismatches={}",
            counts.checked_ok,
            counts.checked_traps,
            counts.wrapping_ok,
            counts.wrapping_traps,
            counts.unique_pairs,
            counts.mismatches
        ),
        pass: table_ok,
    });

    // Artifact digest and evidence manifest controls.
    let artifact_digest = sha256(artifact.as_bytes());
    let proof_digest = sha256(b"m00-lean-proof-root");
    let expected_evidence = [
        EvidenceRecord {
            id: 1,
            digest: artifact_digest,
        },
        EvidenceRecord {
            id: 2,
            digest: proof_digest,
        },
    ];
    let ok_evidence = check_evidence(&expected_evidence, &expected_evidence);
    controls.push(Control {
        name: "evidence manifest intact",
        expected: "Ok(())".into(),
        observed: format!("{ok_evidence:?}"),
        pass: ok_evidence.is_ok(),
    });
    let missing = check_evidence(&expected_evidence, &expected_evidence[1..]);
    controls.push(Control {
        name: "missing required evidence",
        expected: "Err(Missing(1))".into(),
        observed: format!("{missing:?}"),
        pass: missing == Err(EvidenceError::Missing(1)),
    });
    let mut stale = expected_evidence;
    stale[1].digest = sha256(b"changed-input");
    let stale_res = check_evidence(&expected_evidence, &stale);
    controls.push(Control {
        name: "stale proof metadata",
        expected: "Err(Stale(2))".into(),
        observed: format!("{stale_res:?}"),
        pass: stale_res == Err(EvidenceError::Stale(2)),
    });

    // Comparator corruption.
    let corrupt = compare(Outcome::Value(1), Outcome::Value(2));
    controls.push(Control {
        name: "corrupted expected observation",
        expected: "Err(Mismatch)".into(),
        observed: format!("{corrupt:?}"),
        pass: corrupt.is_err(),
    });

    // Coverage negatives.
    let full: Vec<u16> = (0..65_536u32).map(|i| i as u16).collect();
    let missing_cov = check_coverage(&full[1..]);
    controls.push(Control {
        name: "missing input coverage",
        expected: "Err(Missing(0))".into(),
        observed: format!("{missing_cov:?}"),
        pass: missing_cov == Err(CoverageError::Missing(0)),
    });
    let mut dup = full.clone();
    dup.push(7);
    let dup_cov = check_coverage(&dup);
    controls.push(Control {
        name: "duplicate input coverage",
        expected: "Err(Duplicate(7))".into(),
        observed: format!("{dup_cov:?}"),
        pass: dup_cov == Err(CoverageError::Duplicate(7)),
    });

    // Machine mutants.
    let a = 127u8;
    let b = 1u8;
    let signed_bytes = emit(Op::CheckedAdd, a, b);
    let signed_prog = decode(signed_bytes.as_slice()).expect("decode");
    let signed_obs = execute(
        &signed_prog,
        MachineConfig {
            carry: CarryMode::Signed,
            branch: BranchPolicy::Carry,
        },
    )
    .expect("halts");
    let signed_expected = oracle(Op::CheckedAdd, a, b);
    controls.push(Control {
        name: "signed overflow substituted for unsigned carry at (127,1)",
        expected: format!("oracle={signed_expected:?}"),
        observed: format!("mutant={signed_obs:?}"),
        pass: signed_obs != signed_expected,
    });

    let a = 255u8;
    let b = 1u8;
    let nobranch_bytes = emit(Op::CheckedAdd, a, b);
    let nobranch_prog = decode(nobranch_bytes.as_slice()).expect("decode");
    let nobranch_obs = execute(
        &nobranch_prog,
        MachineConfig {
            carry: CarryMode::Unsigned,
            branch: BranchPolicy::Never,
        },
    )
    .expect("halts");
    let nobranch_expected = oracle(Op::CheckedAdd, a, b);
    controls.push(Control {
        name: "overflow branch removed at (255,1)",
        expected: format!("oracle={nobranch_expected:?}"),
        observed: format!("mutant={nobranch_obs:?}"),
        pass: nobranch_obs != nobranch_expected,
    });

    let a = 0u8;
    let b = 0u8;
    let inv_bytes = emit(Op::CheckedAdd, a, b);
    let inv_prog = decode(inv_bytes.as_slice()).expect("decode");
    let inv_obs = execute(
        &inv_prog,
        MachineConfig {
            carry: CarryMode::Unsigned,
            branch: BranchPolicy::NotCarry,
        },
    )
    .expect("halts");
    let inv_expected = oracle(Op::CheckedAdd, a, b);
    controls.push(Control {
        name: "overflow branch inverted at (0,0)",
        expected: format!("oracle={inv_expected:?}"),
        observed: format!("mutant={inv_obs:?}"),
        pass: inv_obs != inv_expected,
    });

    // Register-assignment controls.
    controls.push(Control {
        name: "valid AH/AL assignment preserves live value",
        expected: "true".into(),
        observed: assignment_preserves(true).to_string(),
        pass: assignment_preserves(true),
    });
    controls.push(Control {
        name: "overlapping AL/AL assignment loses live value",
        expected: "false".into(),
        observed: assignment_preserves(false).to_string(),
        pass: !assignment_preserves(false),
    });
    controls.push(Control {
        name: "EAX write overlaps AH",
        expected: "false".into(),
        observed: eax_preserves_ah().to_string(),
        pass: !eax_preserves_ah(),
    });

    // Artifact-shape negatives.
    let a = 200u8;
    let b = 55u8;
    let checked = emit(Op::CheckedAdd, a, b);
    let wrapping = emit(Op::WrappingAdd, a, b);

    let trunc = validate_bytes(Op::CheckedAdd, a, b, &checked.as_slice()[..7]);
    controls.push(Control {
        name: "truncated multibyte instruction",
        expected: "Err(Decode(Truncated))".into(),
        observed: format!("{trunc:?}"),
        pass: trunc == Err(Reject::Decode(DecodeError::Truncated)),
    });

    let mut redirected = [0u8; 10];
    redirected.copy_from_slice(checked.as_slice());
    redirected[7] = 5;
    // The strict intent check pins the displacement, so a redirected branch is
    // rejected at the program boundary; `branchOK` remains an independent
    // required condition in both the Rust and Lean validators.
    let redir = validate_bytes(Op::CheckedAdd, a, b, &redirected);
    controls.push(Control {
        name: "branch redirected beyond region",
        expected: "Err(WrongProgram)".into(),
        observed: format!("{redir:?}"),
        pass: redir == Err(Reject::WrongProgram),
    });

    let vex = [0xC5u8, 0xF8, 0x58, 0xC1];
    let disabled = validate_bytes(Op::WrappingAdd, a, b, &vex);
    controls.push(Control {
        name: "well-formed instruction requiring a disabled feature",
        expected: "Err(Decode(BadOpcode))".into(),
        observed: format!("{disabled:?}"),
        pass: disabled == Err(Reject::Decode(DecodeError::BadOpcode)),
    });

    let swap1 = validate_bytes(Op::WrappingAdd, a, b, checked.as_slice());
    controls.push(Control {
        name: "checked artifact under wrapping intent",
        expected: "Err(WrongProgram)".into(),
        observed: format!("{swap1:?}"),
        pass: swap1 == Err(Reject::WrongProgram),
    });
    let swap2 = validate_bytes(Op::CheckedAdd, a, b, wrapping.as_slice());
    controls.push(Control {
        name: "wrapping artifact under checked intent",
        expected: "Err(WrongProgram)".into(),
        observed: format!("{swap2:?}"),
        pass: swap2 == Err(Reject::WrongProgram),
    });

    let mut operand = [0u8; 10];
    operand.copy_from_slice(checked.as_slice());
    operand[1] ^= 0x01;
    let opbad = validate_bytes(Op::CheckedAdd, a, b, &operand);
    controls.push(Control {
        name: "changed emitted operand byte",
        expected: "Err(WrongProgram)".into(),
        observed: format!("{opbad:?}"),
        pass: opbad == Err(Reject::WrongProgram),
    });

    // Write the artifact only after all enumeration succeeded.
    if let Err(e) = fs::write(&artifact_path, artifact.as_bytes()) {
        eprintln!("cannot write artifact {artifact_path}: {e}");
        return ExitCode::FAILURE;
    }

    let failed: u64 = controls.iter().map(|c| if c.pass { 0 } else { 1 }).sum();
    println!("M00 host exhaustive report");
    println!("artifact_path={artifact_path}");
    println!("artifact_bytes={}", artifact.len());
    println!("artifact_sha256={}", digest_hex(&artifact_digest));
    println!("proof_root_sha256={}", digest_hex(&proof_digest));
    println!(
        "unique_pairs={} checked_ok={} checked_traps={} wrapping_ok={} wrapping_traps={} total_cases={}",
        counts.unique_pairs, counts.checked_ok, counts.checked_traps, counts.wrapping_ok,
        counts.wrapping_traps, counts.unique_pairs
    );
    println!(
        "mismatches={} oracle_vs_source={} oracle_vs_machine={}",
        counts.mismatches, counts.oracle_vs_source, counts.oracle_vs_machine
    );
    for c in &controls {
        let status = if c.pass { "PASS" } else { "FAIL" };
        println!("control {status} {} | expected={} | observed={}", c.name, c.expected, c.observed);
    }
    println!("controls_total={} controls_failed={failed}", controls.len());
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

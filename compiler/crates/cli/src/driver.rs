//! Shared real source-to-executable compiler driver (`hova build`).
//!
//! Pipeline:
//!   parse_source -> check_module -> lower_module -> validate_sir_module
//!   -> lower_sir_module_to_mir -> validate_mir_module -> alloc_fn -> validate_alloc
//!   -> codegen::compile_to_text -> emit_elf64_rel -> GNU ld (private temp dir)
//!   -> validate_elf64_exec -> atomic local publish
//!
//! Deferred features/targets (`relaxedWeakMemory`, `riscv64Target`,
//! `aarch64Target`, `avx512`) and unknown identifiers are rejected before
//! performing compilation or creating any output artifact.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use hova_encode::elf::{emit_elf64_rel, validate_elf64_rel};
use hova_encode::target::{resolve_target, TargetError};
use hova_ext::{require_authorized, ExtRow};
use hova_frontend::{ast::module_fingerprint, parse_source};
use hova_link::validate_elf64_exec;
use hova_mir::{lower_sir_module_to_mir, validate_mir_module, BASELINE64};
use hova_regalloc::linear::{alloc_fn, validate_alloc, AllocConfig, ValidatedAlloc};
use hova_semantic::check_module;
use hova_sir::{lower_module, validate_sir_module};

use crate::codegen::compile_to_text;

#[derive(Clone, Debug)]
pub struct BuildOptions {
    pub source_path: String,
    pub output_path: String,
    pub entry_fn: Option<String>,
    pub cli_args: Vec<i128>,
    pub target_name: String,
    pub opt_mode: String,
    pub no_spill: bool,
    pub print_result: bool,
    pub features: Vec<String>,
    pub report_path: Option<String>,
}

fn check_feature_policy(feat: &str) -> Result<(), String> {
    let row = match feat {
        "fpF64CanonicalNan" => ExtRow::FpF64CanonicalNan,
        "simdSse2Lane128" => ExtRow::SimdSse2Lane128,
        "atomicAcqRel" => ExtRow::AtomicAcqRel,
        "avx512" => ExtRow::Avx512,
        "aarch64Target" => ExtRow::Aarch64Target,
        "riscv64Target" => ExtRow::Riscv64Target,
        "relaxedWeakMemory" => ExtRow::RelaxedWeakMemory,
        other => {
            return Err(format!("ERR_POLICY_UNKNOWN_FEATURE unknown feature '{}'", other));
        }
    };
    if !require_authorized(row) {
        return Err(format!(
            "ERR_POLICY_DEFERRED_FEATURE feature '{}' is DEFERRED and cannot be activated",
            feat
        ));
    }
    Ok(())
}

pub fn parse_build_args(args: &[String]) -> Result<BuildOptions, String> {
    let mut source_path: Option<String> = None;
    let mut output_path: Option<String> = None;
    let mut entry_fn: Option<String> = None;
    let mut cli_args: Vec<i128> = Vec::new();
    let mut target_name = String::from("baseline64");
    let mut opt_mode = String::from("none");
    let mut no_spill = false;
    let mut print_result = true;
    let mut features: Vec<String> = Vec::new();
    let mut report_path: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-o" | "--out" => {
                i += 1;
                output_path = Some(args.get(i).ok_or("missing value for -o")?.clone());
            }
            "--fn" => {
                i += 1;
                entry_fn = Some(args.get(i).ok_or("missing value for --fn")?.clone());
            }
            "--args" => {
                i += 1;
                let s = args.get(i).ok_or("missing value for --args")?;
                if !s.is_empty() {
                    for part in s.split(',') {
                        let v: i128 = part
                            .trim()
                            .parse()
                            .map_err(|_| format!("invalid integer arg '{}'", part))?;
                        cli_args.push(v);
                    }
                }
            }
            "--target" => {
                i += 1;
                target_name = args.get(i).ok_or("missing value for --target")?.clone();
            }
            "--opt" => {
                i += 1;
                opt_mode = args.get(i).ok_or("missing value for --opt")?.clone();
            }
            "--no-spill" => {
                no_spill = true;
            }
            "--exit-status" => {
                print_result = false;
            }
            "--feature" => {
                i += 1;
                features.push(args.get(i).ok_or("missing value for --feature")?.clone());
            }
            "--report" => {
                i += 1;
                report_path = Some(args.get(i).ok_or("missing value for --report")?.clone());
            }
            other if !other.starts_with('-') && source_path.is_none() => {
                source_path = Some(String::from(other));
            }
            other => {
                return Err(format!("unknown or unexpected build argument: {}", other));
            }
        }
        i += 1;
    }

    let source_path = source_path.ok_or("missing <source> argument for hova build")?;
    let output_path = output_path.ok_or("missing -o <output> argument for hova build")?;
    if !matches!(opt_mode.as_str(), "none" | "fold" | "copy" | "all") {
        return Err(format!(
            "unsupported --opt mode '{}' (expected none|fold|copy|all)",
            opt_mode
        ));
    }

    Ok(BuildOptions {
        source_path,
        output_path,
        entry_fn,
        cli_args,
        target_name,
        opt_mode,
        no_spill,
        print_result,
        features,
        report_path,
    })
}

fn private_temp_dir(tag: &str) -> Result<PathBuf, String> {
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("hova_build_{}_{}", tag, pid));
    fs::create_dir_all(&dir).map_err(|e| format!("cannot create staging dir: {}", e))?;
    Ok(dir)
}

pub fn run_build(args: &[String]) -> ExitCode {
    let opts = match parse_build_args(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("BUILD_ERR {}", e);
            return ExitCode::from(2);
        }
    };

    // Guard 1: reject deferred/unknown targets and features BEFORE doing any work
    // or creating any output artifact.
    let target = match resolve_target(&opts.target_name) {
        Ok(t) => t,
        Err(TargetError::DeferredTarget(id)) => {
            eprintln!(
                "ERR_POLICY_DEFERRED_TARGET target '{}' is DEFERRED and cannot be activated",
                id
            );
            return ExitCode::from(3);
        }
        Err(TargetError::UnknownTarget) => {
            eprintln!("ERR_POLICY_UNKNOWN_TARGET unknown target '{}'", opts.target_name);
            return ExitCode::from(3);
        }
    };
    for feat in &opts.features {
        if let Err(e) = check_feature_policy(feat) {
            eprintln!("{}", e);
            return ExitCode::from(3);
        }
    }

    // Read source.
    let src = match fs::read_to_string(&opts.source_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("BUILD_ERR cannot read '{}': {}", opts.source_path, e);
            return ExitCode::from(1);
        }
    };

    // Stage 1: Parse
    let ast = match parse_source(&src) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("BUILD_ERR parse: {:?}", e);
            return ExitCode::from(1);
        }
    };
    let src_fp = module_fingerprint(&ast);

    // Stage 2: Type & Effect Check
    let tm = match check_module(&ast) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("BUILD_ERR semantic: {:?}", e);
            return ExitCode::from(1);
        }
    };

    // Stage 3: SIR Lowering + Validation
    let sm = lower_module(&tm);
    if let Err(e) = validate_sir_module(&sm) {
        eprintln!("BUILD_ERR sir_validate: {:?}", e);
        return ExitCode::from(1);
    }

    // Stage 4: MIR Lowering + Validation
    let mut mm = match lower_sir_module_to_mir(&sm) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("BUILD_ERR mir_lower: {}", e);
            return ExitCode::from(1);
        }
    };
    if let Err(e) = validate_mir_module(BASELINE64, &mm) {
        eprintln!("BUILD_ERR mir_validate: {:?}", e);
        return ExitCode::from(1);
    }

    // Stage 4b: Verified MIR Optimisation (--opt none|fold|copy|all)
    let opt_stats = apply_verified_mir_opt(&mut mm, &opts.opt_mode);
    if opts.opt_mode != "none" {
        if opt_stats.proof_status != "theorem_available" {
            eprintln!("BUILD_ERR opt_proof_invalid: status={}", opt_stats.proof_status);
            return ExitCode::from(4);
        }
        if let Err(e) = validate_mir_module(BASELINE64, &mm) {
            eprintln!("BUILD_ERR mir_validate_post_opt: {:?}", e);
            return ExitCode::from(1);
        }
    }

    // Select entry function.
    let entry_name = match &opts.entry_fn {
        Some(n) => n.clone(),
        None => {
            if let Some(m) = mm.fns.iter().find(|f| f.name == "main") {
                m.name.clone()
            } else if let Some(first) = mm.fns.first() {
                first.name.clone()
            } else {
                eprintln!("BUILD_ERR module contains no functions");
                return ExitCode::from(1);
            }
        }
    };

    // Stage 5: Register Allocation + Validation
    let cfg = AllocConfig {
        allow_spill: !opts.no_spill,
        ..AllocConfig::default()
    };
    let mut allocs: Vec<ValidatedAlloc> = Vec::with_capacity(mm.fns.len());
    let mut total_spills = 0usize;
    let mut max_frame = 0usize;
    for f in &mm.fns {
        let res = match alloc_fn(&cfg, f) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("BUILD_ERR regalloc fn '{}': {:?}", f.name, e);
                return ExitCode::from(1);
            }
        };
        let validated = match validate_alloc(&cfg, f, &res) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("BUILD_ERR regalloc_validate fn '{}': {:?}", f.name, e);
                return ExitCode::from(1);
            }
        };
        total_spills += validated.inner().spill_slots;
        if validated.inner().frame_size > max_frame {
            max_frame = validated.inner().frame_size;
        }
        allocs.push(validated);
    }

    // Stage 6: Codegen (real instruction selection + layout from allocated MIR)
    let pairs: Vec<_> = mm.fns.iter().zip(allocs.iter()).collect();
    let compiled = match compile_to_text(
        &target,
        &pairs,
        &entry_name,
        &opts.cli_args,
        opts.print_result,
    ) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("BUILD_ERR codegen: {}", e);
            return ExitCode::from(1);
        }
    };

    // Stage 7: Emit & validate narrow ELF64 ET_REL object in private staging dir.
    let stage = match private_temp_dir("stage") {
        Ok(d) => d,
        Err(e) => {
            eprintln!("BUILD_ERR {}", e);
            return ExitCode::from(1);
        }
    };
    let obj_bytes = emit_elf64_rel(&compiled.text, "_start");
    if let Err(e) = validate_elf64_rel(&obj_bytes) {
        let _ = fs::remove_dir_all(&stage);
        eprintln!("BUILD_ERR elf_rel_validate: {:?}", e);
        return ExitCode::from(1);
    }
    let obj_path = stage.join("out.o");
    let exe_path = stage.join("out.elf");
    if let Err(e) = fs::write(&obj_path, &obj_bytes) {
        let _ = fs::remove_dir_all(&stage);
        eprintln!("BUILD_ERR write obj: {}", e);
        return ExitCode::from(1);
    }

    // Stage 8: Link with pinned GNU ld (external linker, untrusted until validated).
    let ld_status = Command::new("ld")
        .arg("-o")
        .arg(&exe_path)
        .arg(&obj_path)
        .status();
    match ld_status {
        Ok(s) if s.success() => {}
        Ok(s) => {
            let _ = fs::remove_dir_all(&stage);
            eprintln!("BUILD_ERR ld failed with status {:?}", s.code());
            return ExitCode::from(1);
        }
        Err(e) => {
            let _ = fs::remove_dir_all(&stage);
            eprintln!("BUILD_ERR failed to invoke ld: {}", e);
            return ExitCode::from(1);
        }
    }

    // Stage 9: Validate the exact linked executable bytes before publishing.
    let exe_bytes = match fs::read(&exe_path) {
        Ok(b) => b,
        Err(e) => {
            let _ = fs::remove_dir_all(&stage);
            eprintln!("BUILD_ERR read linked exe: {}", e);
            return ExitCode::from(1);
        }
    };
    let e_entry = match validate_elf64_exec(&exe_bytes, &compiled.text) {
        Ok(addr) => addr,
        Err(e) => {
            let _ = fs::remove_dir_all(&stage);
            eprintln!("BUILD_ERR elf_exec_validate: {:?}", e);
            return ExitCode::from(1);
        }
    };

    // Publish atomically via sibling temp file + rename only after validation passes.
    if let Err(e) = atomic_publish(&opts.output_path, &exe_bytes, true) {
        let _ = fs::remove_dir_all(&stage);
        eprintln!("BUILD_ERR publish '{}': {}", opts.output_path, e);
        return ExitCode::from(1);
    }
    let _ = fs::remove_dir_all(&stage);

    if let Some(rp) = &opts.report_path {
        let opt_requested = opts.opt_mode != "none";
        let opt_executed = opt_requested && opt_stats.proof_status == "theorem_available";
        let opt_transformed = opt_stats.folded_count > 0 || opt_stats.copied_count > 0;
        let opt_noop = opt_executed && !opt_transformed;
        let opt_validated = opt_executed;
        let opt_emitted = opt_executed;
        let report = format!(
            "BUILD_REPORT\nsource={}\nsource_fp={}\ntarget={}\nentry_fn={}\nopt_mode={}\nopt_before_digest={}\nopt_after_digest={}\nopt_proof_status={}\nopt_requested={}\nopt_executed={}\nopt_noop={}\nopt_transformed={}\nopt_validated={}\nopt_emitted={}\nopt_fold_status={}\nopt_fold_count={}\nopt_copy_status={}\nopt_copy_count={}\nfns={}\ntext_bytes={}\nobj_bytes={}\nexe_bytes={}\ne_entry=0x{:x}\ntrap_off={}\nspills={}\nmax_frame={}\noutput={}\n",
            opts.source_path,
            src_fp,
            target.name,
            entry_name,
            opts.opt_mode,
            opt_stats.before_digest,
            opt_stats.after_digest,
            opt_stats.proof_status,
            opt_requested,
            opt_executed,
            opt_noop,
            opt_transformed,
            opt_validated,
            opt_emitted,
            opt_stats.fold_status,
            opt_stats.folded_count,
            opt_stats.copy_status,
            opt_stats.copied_count,
            compiled.fn_count,
            compiled.text.len(),
            obj_bytes.len(),
            exe_bytes.len(),
            e_entry,
            compiled.trap_off,
            total_spills,
            max_frame,
            opts.output_path
        );
        if let Err(e) = atomic_publish(rp, report.as_bytes(), false) {
            eprintln!("BUILD_ERR write report '{}': {}", rp, e);
            return ExitCode::from(1);
        }
    }

    println!(
        "BUILD_OK target={} fn={} source_fp={} fns={} text_bytes={} exe_bytes={} e_entry=0x{:x} trap_off={} spills={} out={}",
        target.name,
        entry_name,
        src_fp,
        compiled.fn_count,
        compiled.text.len(),
        exe_bytes.len(),
        e_entry,
        compiled.trap_off,
        total_spills,
        opts.output_path
    );
    ExitCode::SUCCESS
}

fn fnv1a_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", h)
}

struct OptStats {
    before_digest: String,
    after_digest: String,
    proof_status: &'static str,
    fold_status: &'static str,
    copy_status: &'static str,
    folded_count: usize,
    copied_count: usize,
}

fn checked_in_width(w: hova_mir::isa::RegWidth, is_signed: bool, val: i128) -> bool {
    match (w, is_signed) {
        (hova_mir::isa::RegWidth::W8, false) => (0..=255).contains(&val),
        (hova_mir::isa::RegWidth::W8, true) => (-128..=127).contains(&val),
        (hova_mir::isa::RegWidth::W16, false) => (0..=65535).contains(&val),
        (hova_mir::isa::RegWidth::W16, true) => (-32768..=32767).contains(&val),
        (hova_mir::isa::RegWidth::W32, false) => (0..=4294967295).contains(&val),
        (hova_mir::isa::RegWidth::W32, true) => (-2147483648..=2147483647).contains(&val),
        (hova_mir::isa::RegWidth::W64, false) => (0..=(u64::MAX as i128)).contains(&val),
        (hova_mir::isa::RegWidth::W64, true) => ((i64::MIN as i128)..=(i64::MAX as i128)).contains(&val),
    }
}

const APPROVED_PROOF_ROOT_SHA256: &str =
    "d60422af6a6470bab061e85a6fa6582419542eb33e7a08ace8774dcbf19296bb";

fn atomic_publish(target_path: &str, bytes: &[u8], executable: bool) -> Result<(), String> {
    let dest = Path::new(target_path);
    let parent = match dest.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let stage = parent.join(format!(".hova_stage_{}_{}.tmp", pid, nanos));

    if let Err(e) = fs::write(&stage, bytes) {
        let _ = fs::remove_file(&stage);
        return Err(format!("write stage: {}", e));
    }
    let written = fs::metadata(&stage).map(|m| m.len()).unwrap_or(0);
    if written != bytes.len() as u64 {
        let _ = fs::remove_file(&stage);
        return Err(format!(
            "stage size mismatch: expected {}, got {}",
            bytes.len(),
            written
        ));
    }
    if executable {
        if let Ok(meta) = fs::metadata(&stage) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            if let Err(e) = fs::set_permissions(&stage, perms) {
                let _ = fs::remove_file(&stage);
                return Err(format!("chmod stage: {}", e));
            }
        }
    }
    if let Err(e) = fs::rename(&stage, dest) {
        let _ = fs::remove_file(&stage);
        return Err(format!("rename stage: {}", e));
    }
    Ok(())
}

fn sha256_regular_non_symlink(p: &Path) -> Option<Result<String, &'static str>> {
    let sym_meta = match fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(_) => return None,
    };
    if sym_meta.file_type().is_symlink() || !sym_meta.is_file() || sym_meta.len() == 0 {
        return Some(Err("invalid_proof"));
    }
    let out = Command::new("sha256sum").arg(p).output().ok()?;
    if !out.status.success() {
        return Some(Err("invalid_proof"));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let got = stdout
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if got.len() == 64 {
        Some(Ok(got))
    } else {
        Some(Err("invalid_proof"))
    }
}

/// Verify proof artifact integrity against the pinned `formal/proof_root.sha256`
/// AND verify the manifest digest itself against `APPROVED_PROOF_ROOT_SHA256`
/// (defeating joint substitution of `HOVA_PROOF_DIR` + `HOVA_PROOF_ROOT`).
pub fn check_opt_proof_status() -> &'static str {
    let proof_dir = std::env::var("HOVA_PROOF_DIR")
        .unwrap_or_else(|_| String::from("formal/.lake/build/lib/lean"));
    let root_manifest = std::env::var("HOVA_PROOF_ROOT")
        .unwrap_or_else(|_| String::from("formal/proof_root.sha256"));
    let root_path = Path::new(&root_manifest);
    match sha256_regular_non_symlink(root_path) {
        None => return "missing_proof",
        Some(Err(e)) => return e,
        Some(Ok(got)) => {
            if got != APPROVED_PROOF_ROOT_SHA256 {
                return "invalid_proof";
            }
        }
    }

    let base = Path::new(&proof_dir);
    let mut expected: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    match fs::read_to_string(root_path) {
        Ok(content) => {
            for line in content.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() == 2 && parts[0].len() == 64 {
                    let key = parts[1].replace('\\', "/");
                    if key.ends_with("Opt/Proofs.olean") {
                        expected.insert(String::from("Opt/Proofs.olean"), parts[0].to_ascii_lowercase());
                    } else if key.ends_with("Opt/MirOpt.olean") {
                        expected.insert(String::from("Opt/MirOpt.olean"), parts[0].to_ascii_lowercase());
                    } else if key.ends_with("bin/opt_check") {
                        expected.insert(String::from("opt_check"), parts[0].to_ascii_lowercase());
                    }
                }
            }
        }
        Err(_) => return "missing_proof",
    }

    for rel in ["Opt/Proofs.olean", "Opt/MirOpt.olean"] {
        let Some(exp_sha) = expected.get(rel) else {
            return "invalid_proof";
        };
        match sha256_regular_non_symlink(&base.join(rel)) {
            None => return "missing_proof",
            Some(Err(e)) => return e,
            Some(Ok(got_sha)) => {
                if got_sha != *exp_sha {
                    return "invalid_proof";
                }
            }
        }
    }

    let Some(exp_checker_sha) = expected.get("opt_check") else {
        return "invalid_proof";
    };
    let checker_path = base
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("bin/opt_check"))
        .unwrap_or_else(|| PathBuf::from("formal/.lake/build/bin/opt_check"));
    match sha256_regular_non_symlink(&checker_path) {
        None => return "missing_proof",
        Some(Err(e)) => return e,
        Some(Ok(got_sha)) => {
            if got_sha != *exp_checker_sha {
                return "invalid_proof";
            }
        }
    }
    "theorem_available"
}

fn apply_verified_mir_opt(mm: &mut hova_mir::ir::MirModule, mode: &str) -> OptStats {
    use hova_mir::ir::{format_mir_module, MirInstr};
    use std::collections::BTreeMap;

    let before_digest = fnv1a_hex(&format_mir_module(mm));
    let proof_status = check_opt_proof_status();

    let want_fold = mode == "fold" || mode == "all";
    let want_copy = mode == "copy" || mode == "all";

    if (want_fold || want_copy) && proof_status != "theorem_available" {
        return OptStats {
            before_digest: before_digest.clone(),
            after_digest: before_digest,
            proof_status,
            fold_status: if want_fold { proof_status } else { "disabled" },
            copy_status: if want_copy { proof_status } else { "disabled" },
            folded_count: 0,
            copied_count: 0,
        };
    }

    let mut folded_count = 0usize;
    let mut copied_count = 0usize;

    if want_copy {
        for f in &mut mm.fns {
            for bb in &mut f.blocks {
                let mut aliases: BTreeMap<usize, usize> = BTreeMap::new();
                for ins in &mut bb.instrs {
                    match ins {
                        MirInstr::Mov { dst, src, .. } => {
                            let resolved = *aliases.get(src).unwrap_or(src);
                            if resolved != *src {
                                *src = resolved;
                                copied_count += 1;
                            }
                            aliases.retain(|_, v| *v != *dst);
                            aliases.insert(*dst, resolved);
                        }
                        MirInstr::MovImm { dst, .. } => {
                            aliases.retain(|_, v| *v != *dst);
                            aliases.remove(dst);
                        }
                        MirInstr::Add { dst, lhs, rhs, .. }
                        | MirInstr::Sub { dst, lhs, rhs, .. }
                        | MirInstr::Imul { dst, lhs, rhs, .. } => {
                            if let Some(&r) = aliases.get(lhs) {
                                if r != *lhs {
                                    *lhs = r;
                                    copied_count += 1;
                                }
                            }
                            if let Some(&r) = aliases.get(rhs) {
                                if r != *rhs {
                                    *rhs = r;
                                    copied_count += 1;
                                }
                            }
                            aliases.retain(|_, v| *v != *dst);
                            aliases.remove(dst);
                        }
                        MirInstr::Cmp { lhs, rhs, .. } => {
                            if let Some(&r) = aliases.get(lhs) {
                                if r != *lhs {
                                    *lhs = r;
                                    copied_count += 1;
                                }
                            }
                            if let Some(&r) = aliases.get(rhs) {
                                if r != *rhs {
                                    *rhs = r;
                                    copied_count += 1;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    if want_fold {
        for f in &mut mm.fns {
            for bb in &mut f.blocks {
                let mut consts: BTreeMap<usize, i128> = BTreeMap::new();
                for ins in &mut bb.instrs {
                    match ins {
                        MirInstr::MovImm { dst, val, .. } => {
                            consts.insert(*dst, *val);
                        }
                        MirInstr::Mov { dst, src, .. } => {
                            if let Some(&v) = consts.get(src) {
                                consts.insert(*dst, v);
                            } else {
                                consts.remove(dst);
                            }
                        }
                        MirInstr::Add {
                            dst,
                            lhs,
                            rhs,
                            w,
                            is_signed,
                            must_consume_flags,
                            orig,
                        } => {
                            // Never fold flag-producing checked ops here (preserve trap sites!).
                            if !*must_consume_flags {
                                if let (Some(&a), Some(&b)) = (consts.get(lhs), consts.get(rhs)) {
                                    if let Some(res) = a.checked_add(b) {
                                        if checked_in_width(*w, *is_signed, res) {
                                            let d = *dst;
                                            let ww = *w;
                                            let oo = *orig;
                                            *ins = MirInstr::MovImm {
                                                dst: d,
                                                w: ww,
                                                val: res,
                                                orig: oo,
                                            };
                                            consts.insert(d, res);
                                            folded_count += 1;
                                            continue;
                                        }
                                    }
                                }
                            }
                            consts.remove(dst);
                        }
                        MirInstr::Sub {
                            dst,
                            lhs,
                            rhs,
                            w,
                            is_signed,
                            must_consume_flags,
                            orig,
                        } => {
                            if !*must_consume_flags {
                                if let (Some(&a), Some(&b)) = (consts.get(lhs), consts.get(rhs)) {
                                    if let Some(res) = a.checked_sub(b) {
                                        if checked_in_width(*w, *is_signed, res) {
                                            let d = *dst;
                                            let ww = *w;
                                            let oo = *orig;
                                            *ins = MirInstr::MovImm {
                                                dst: d,
                                                w: ww,
                                                val: res,
                                                orig: oo,
                                            };
                                            consts.insert(d, res);
                                            folded_count += 1;
                                            continue;
                                        }
                                    }
                                }
                            }
                            consts.remove(dst);
                        }
                        MirInstr::Imul {
                            dst,
                            lhs,
                            rhs,
                            w,
                            is_signed,
                            must_consume_flags,
                            orig,
                        } => {
                            if !*must_consume_flags {
                                if let (Some(&a), Some(&b)) = (consts.get(lhs), consts.get(rhs)) {
                                    if let Some(res) = a.checked_mul(b) {
                                        if checked_in_width(*w, *is_signed, res) {
                                            let d = *dst;
                                            let ww = *w;
                                            let oo = *orig;
                                            *ins = MirInstr::MovImm {
                                                dst: d,
                                                w: ww,
                                                val: res,
                                                orig: oo,
                                            };
                                            consts.insert(d, res);
                                            folded_count += 1;
                                            continue;
                                        }
                                    }
                                }
                            }
                            consts.remove(dst);
                        }
                        MirInstr::Setcc { dst, .. } => {
                            consts.remove(dst);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    let after_digest = fnv1a_hex(&format_mir_module(mm));
    let fold_status = if !want_fold {
        "disabled"
    } else if folded_count > 0 {
        "applied_transformed"
    } else {
        "applied_noop"
    };
    let copy_status = if !want_copy {
        "disabled"
    } else if copied_count > 0 {
        "applied_transformed"
    } else {
        "applied_noop"
    };

    OptStats {
        before_digest,
        after_digest,
        proof_status,
        fold_status,
        copy_status,
        folded_count,
        copied_count,
    }
}

fn mir_ops_cert(f: &hova_mir::ir::MirFn) -> String {
    use hova_mir::ir::{MirInstr, MirTerm};
    use std::collections::BTreeMap;
    let mut vreg_tags: BTreeMap<usize, String> = BTreeMap::new();
    for (v, _, _) in &f.params {
        vreg_tags.insert(*v, String::from("var"));
    }
    let get_tag = |m: &BTreeMap<usize, String>, v: usize| -> String {
        m.get(&v).cloned().unwrap_or_else(|| String::from("expr"))
    };
    let mut parts: Vec<String> = Vec::new();
    for b in &f.blocks {
        for ins in &b.instrs {
            let (kind, w, otag) = match ins {
                MirInstr::Add { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, String::from("expr"));
                    ("add", w.bits(), t)
                }
                MirInstr::Sub { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, String::from("expr"));
                    ("sub", w.bits(), t)
                }
                MirInstr::Imul { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, String::from("expr"));
                    ("mul", w.bits(), t)
                }
                MirInstr::Cmp { lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    ("cmp", w.bits(), t)
                }
                MirInstr::Test { w, .. } => ("test", w.bits(), String::from("none")),
                MirInstr::Mov { dst, w, .. } => {
                    vreg_tags.insert(*dst, String::from("var"));
                    ("mov", w.bits(), String::from("none"))
                }
                MirInstr::MovImm { dst, val, w, .. } => {
                    vreg_tags.insert(*dst, format!("lit_{}", val));
                    ("mov", w.bits(), String::from("none"))
                }
                MirInstr::Setcc { dst, .. } => {
                    vreg_tags.insert(*dst, String::from("expr"));
                    ("setcc", 8, String::from("none"))
                }
                MirInstr::Avx2Vadd { .. } => ("avx2", 256, String::from("none")),
            };
            parts.push(format!("{}:{}:{}:none:{}", b.id, kind, w, otag));
        }
        let (tkind, tfc) = match &b.term {
            MirTerm::Jmp { .. } => ("jmp", "none"),
            MirTerm::Jcc { cc, .. } => (
                "branch",
                match cc {
                    hova_mir::isa::CondCode::Carry => "carry",
                    hova_mir::isa::CondCode::Overflow => "overflow",
                    hova_mir::isa::CondCode::Eq => "eq",
                    hova_mir::isa::CondCode::Ne => "ne",
                    _ => "cmp",
                },
            ),
            MirTerm::Ret { .. } => ("ret", "none"),
            MirTerm::Trap { .. } => ("trap", "overflow"),
        };
        parts.push(format!("{}:{}:{}:{}:none", b.id, tkind, f.ret_width.bits(), tfc));
    }
    parts.join(";")
}

fn scalar_width_bits(ty: hova_frontend::ScalarType) -> u32 {
    hova_mir::isa::RegWidth::of_scalar(ty).bits()
}

fn scalar_is_signed(ty: hova_frontend::ScalarType) -> bool {
    hova_semantic::types::is_signed(ty)
}

fn ast_expr_tag(e: &hova_frontend::Expr) -> String {
    match e {
        hova_frontend::Expr::IntLit(n) => format!("lit_{}", n),
        hova_frontend::Expr::BoolLit(b) => format!("bool_{}", b),
        hova_frontend::Expr::Var(_) | hova_frontend::Expr::Cast(_, _) => String::from("var"),
        _ => String::from("expr"),
    }
}

fn ast_expr_op_kinds(e: &hova_frontend::Expr, out: &mut Vec<(&'static str, String)>) {
    use hova_frontend::{BinOp, Expr};
    match e {
        Expr::BinOp(op, l, r) => {
            ast_expr_op_kinds(l, out);
            ast_expr_op_kinds(r, out);
            let otag = format!("{},{}", ast_expr_tag(l), ast_expr_tag(r));
            match op {
                BinOp::Add => out.push(("add", otag)),
                BinOp::Sub => out.push(("sub", otag)),
                BinOp::Mul => out.push(("mul", otag)),
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    out.push(("cmp", otag))
                }
                _ => out.push(("op", otag)),
            }
        }
        Expr::UnOp(_, inner) | Expr::Cast(inner, _) => ast_expr_op_kinds(inner, out),
        Expr::Call(callee, args) => {
            for a in args {
                ast_expr_op_kinds(a, out);
            }
            let otag = if args.len() == 2 {
                format!("{},{}", ast_expr_tag(&args[0]), ast_expr_tag(&args[1]))
            } else {
                String::from("none")
            };
            if callee.last().map(|s| s.as_str()) == Some("add") {
                out.push(("add", otag));
            } else if callee.last().map(|s| s.as_str()) == Some("sub") {
                out.push(("sub", otag));
            } else if callee.last().map(|s| s.as_str()) == Some("mul") {
                out.push(("mul", otag));
            }
        }
        Expr::IntLit(_) | Expr::BoolLit(_) | Expr::Var(_) => {}
    }
}

fn ast_stmt_op_kinds(s: &hova_frontend::Stmt, out: &mut Vec<(&'static str, String)>) {
    use hova_frontend::Stmt;
    match s {
        Stmt::Decl { init: Some(e), .. } => ast_expr_op_kinds(e, out),
        Stmt::Assign { op, val, .. } => {
            ast_expr_op_kinds(val, out);
            let otag = format!("var,{}", ast_expr_tag(val));
            match op {
                hova_frontend::AssignOp::AddAssign => out.push(("add", otag)),
                hova_frontend::AssignOp::SubAssign => out.push(("sub", otag)),
                hova_frontend::AssignOp::MulAssign => out.push(("mul", otag)),
                _ => {}
            }
        }
        Stmt::Return(Some(e)) => {
            ast_expr_op_kinds(e, out);
            out.push(("ret", String::from("none")));
        }
        Stmt::Return(None) => out.push(("ret", String::from("none"))),
        Stmt::If { branches, else_body } => {
            for (c, body) in branches {
                ast_expr_op_kinds(c, out);
                out.push(("branch", String::from("none")));
                for st in body {
                    ast_stmt_op_kinds(st, out);
                }
            }
            if let Some(eb) = else_body {
                for st in eb {
                    ast_stmt_op_kinds(st, out);
                }
            }
        }
        Stmt::While { cond, body } => {
            ast_expr_op_kinds(cond, out);
            out.push(("branch", String::from("none")));
            for st in body {
                ast_stmt_op_kinds(st, out);
            }
        }
        Stmt::Call { args, .. } => {
            for a in args {
                ast_expr_op_kinds(a, out);
            }
        }
        _ => {}
    }
}

fn ast_fn_cert_record(digest: &str, f: &hova_frontend::FnDecl) -> String {
    let pwidths: Vec<String> = f
        .params
        .iter()
        .map(|p| scalar_width_bits(p.ty).to_string())
        .collect();
    let ret_ty = f.ret_ty.unwrap_or(hova_frontend::ScalarType::Void);
    let ret_w = scalar_width_bits(ret_ty);
    let ret_s = if scalar_is_signed(ret_ty) { "true" } else { "false" };
    let mut kinds: Vec<(&'static str, String)> = Vec::new();
    for st in &f.body {
        ast_stmt_op_kinds(st, &mut kinds);
    }
    let ops: Vec<String> = kinds
        .into_iter()
        .enumerate()
        .map(|(i, (k, otag))| format!("{}:{}:{}:none:{}", i, k, ret_w, otag))
        .collect();
    format!(
        "AST|{}|{}|{}|{}|{}|{}|{}",
        digest,
        f.name,
        f.params.len(),
        pwidths.join(","),
        ret_w,
        ret_s,
        ops.join(";")
    )
}

fn sir_fn_cert_record(digest: &str, sf: &hova_sir::ir::SirFn) -> String {
    use hova_frontend::BinOp;
    use hova_sir::ir::{SirInstr, SirTerm};
    use std::collections::BTreeMap;
    let mut slot_tags: BTreeMap<usize, String> = BTreeMap::new();
    for (s, _) in &sf.params {
        slot_tags.insert(*s, String::from("var"));
    }
    let get_tag = |m: &BTreeMap<usize, String>, s: usize| -> String {
        m.get(&s).cloned().unwrap_or_else(|| String::from("expr"))
    };
    let pwidths: Vec<String> = sf
        .params
        .iter()
        .map(|(_, ty)| scalar_width_bits(*ty).to_string())
        .collect();
    let ret_w = scalar_width_bits(sf.ret_ty);
    let ret_s = if scalar_is_signed(sf.ret_ty) { "true" } else { "false" };
    let mut parts: Vec<String> = Vec::new();
    for b in &sf.blocks {
        for ins in &b.instrs {
            let (kind, w, otag) = match ins {
                SirInstr::WrapBin { dst, op_name, lhs, rhs, ty, .. } => {
                    let t = format!("{},{}", get_tag(&slot_tags, *lhs), get_tag(&slot_tags, *rhs));
                    slot_tags.insert(*dst, String::from("expr"));
                    let k = match op_name.as_str() {
                        "add" => "add",
                        "sub" => "sub",
                        "mul" => "mul",
                        _ => "op",
                    };
                    (k, scalar_width_bits(*ty), t)
                }
                SirInstr::PureBin { dst, lhs, rhs, op_ty, .. } => {
                    let t = format!("{},{}", get_tag(&slot_tags, *lhs), get_tag(&slot_tags, *rhs));
                    slot_tags.insert(*dst, String::from("expr"));
                    ("cmp", scalar_width_bits(*op_ty), t)
                }
                SirInstr::ConstInt { dst, val, ty, .. } => {
                    slot_tags.insert(*dst, format!("lit_{}", val));
                    ("mov", scalar_width_bits(*ty), String::from("none"))
                }
                SirInstr::ConstBool { dst, val, .. } => {
                    slot_tags.insert(*dst, format!("bool_{}", val));
                    ("mov", 8, String::from("none"))
                }
                SirInstr::Copy { dst, .. } => {
                    slot_tags.insert(*dst, String::from("var"));
                    (
                        "mov",
                        scalar_width_bits(sf.slot_type(*dst).unwrap_or(hova_frontend::ScalarType::I64)),
                        String::from("none"),
                    )
                }
                SirInstr::BitNot { dst, ty, .. } => {
                    slot_tags.insert(*dst, String::from("expr"));
                    ("op", scalar_width_bits(*ty), String::from("none"))
                }
                SirInstr::LogNot { dst, .. } => {
                    slot_tags.insert(*dst, String::from("expr"));
                    ("op", 8, String::from("none"))
                }
                SirInstr::Call { dst, .. } => {
                    if let Some(d) = dst {
                        slot_tags.insert(*d, String::from("expr"));
                    }
                    ("call", ret_w, String::from("none"))
                }
            };
            parts.push(format!("{}:{}:{}:none:{}", b.id, kind, w, otag));
        }
        match &b.term {
            SirTerm::Goto { .. } => parts.push(format!("{}:jmp:{}:none:none", b.id, ret_w)),
            SirTerm::Branch { .. } => parts.push(format!("{}:branch:{}:ne:none", b.id, ret_w)),
            SirTerm::CheckedBin { dst, op, lhs, rhs, op_ty, .. } => {
                let t = format!("{},{}", get_tag(&slot_tags, *lhs), get_tag(&slot_tags, *rhs));
                slot_tags.insert(*dst, String::from("expr"));
                let k = match op {
                    BinOp::Add => "add",
                    BinOp::Sub => "sub",
                    BinOp::Mul => "mul",
                    _ => "op",
                };
                let fc = if scalar_is_signed(*op_ty) {
                    "overflow"
                } else {
                    "carry"
                };
                parts.push(format!("{}:{}:{}:none:{}", b.id, k, scalar_width_bits(*op_ty), t));
                parts.push(format!("{}:branch:{}:{}:none", b.id, ret_w, fc));
            }
            SirTerm::CheckedNeg { dst, ty, .. } => {
                slot_tags.insert(*dst, String::from("expr"));
                parts.push(format!("{}:sub:{}:none:none", b.id, scalar_width_bits(*ty)));
                parts.push(format!("{}:branch:{}:overflow:none", b.id, ret_w));
            }
            SirTerm::CheckedCast { dst, src, dst_ty, .. } => {
                use hova_frontend::ScalarType;
                let src_ty = sf.slot_type(*src).unwrap_or(*dst_ty);
                slot_tags.insert(*dst, String::from("var"));
                let lossless = src_ty == *dst_ty
                    || matches!(
                        (src_ty, *dst_ty),
                        (ScalarType::U8, ScalarType::U16 | ScalarType::U32 | ScalarType::U64 | ScalarType::I16 | ScalarType::I32 | ScalarType::I64)
                        | (ScalarType::U16, ScalarType::U32 | ScalarType::U64 | ScalarType::I32 | ScalarType::I64)
                        | (ScalarType::U32, ScalarType::U64 | ScalarType::I64)
                        | (ScalarType::I8, ScalarType::I16 | ScalarType::I32 | ScalarType::I64)
                        | (ScalarType::I16, ScalarType::I32 | ScalarType::I64)
                        | (ScalarType::I32, ScalarType::I64)
                    );
                parts.push(format!("{}:mov:{}:none:none", b.id, scalar_width_bits(*dst_ty)));
                if lossless {
                    parts.push(format!("{}:jmp:{}:none:none", b.id, ret_w));
                } else {
                    parts.push(format!("{}:branch:{}:overflow:none", b.id, ret_w));
                }
            }
            SirTerm::Ret { .. } => parts.push(format!("{}:ret:{}:none:none", b.id, ret_w)),
            SirTerm::Trap { .. } => parts.push(format!("{}:trap:{}:overflow:none", b.id, ret_w)),
        }
    }
    format!(
        "SIR|{}|{}|{}|{}|{}|{}|{}",
        digest,
        sf.name,
        sf.params.len(),
        pwidths.join(","),
        ret_w,
        ret_s,
        parts.join(";")
    )
}

/// Export canonical host-correspondence certificate (CERT_VERSION|2) with
/// INDEPENDENTLY extracted AST, SIR, MIR, and ALLOC stage records for
/// verification by Lean's `corr_check` executable (`Compose.Corr.checkPipelineCorr`).
pub fn run_export_correspondence(args: &[String]) -> ExitCode {
    if args.len() < 2 {
        eprintln!("usage: hova export-correspondence <source.hova> <out.cert>");
        return ExitCode::from(2);
    }
    let src_path = &args[0];
    let out_path = &args[1];
    let src = match fs::read_to_string(src_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("CORR_EXPORT_ERR read '{}': {}", src_path, e);
            return ExitCode::from(1);
        }
    };
    let digest = fnv1a_hex(&src);
    let ast = match parse_source(&src) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("CORR_EXPORT_ERR parse: {:?}", e);
            return ExitCode::from(1);
        }
    };
    let tm = match check_module(&ast) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("CORR_EXPORT_ERR semantic: {:?}", e);
            return ExitCode::from(1);
        }
    };
    let sm = lower_module(&tm);
    if let Err(e) = validate_sir_module(&sm) {
        eprintln!("CORR_EXPORT_ERR sir_validate: {:?}", e);
        return ExitCode::from(1);
    }
    let mm = match lower_sir_module_to_mir(&sm) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("CORR_EXPORT_ERR mir_lower: {}", e);
            return ExitCode::from(1);
        }
    };
    if let Err(e) = validate_mir_module(BASELINE64, &mm) {
        eprintln!("CORR_EXPORT_ERR mir_validate: {:?}", e);
        return ExitCode::from(1);
    }

    let cfg = AllocConfig::default();
    let mut lines: Vec<String> = Vec::new();
    lines.push(String::from("CERT_VERSION|3"));
    lines.push(String::from("TARGET|baseline64"));
    lines.push(String::from("OPT_MODE|none"));
    lines.push(format!("DIGEST|{}", digest));

    // Stage 1: independent AST records from parsed AST.
    for item in &ast.items {
        if let hova_frontend::Item::Fn(fd) = item {
            lines.push(ast_fn_cert_record(&digest, fd));
        }
    }
    // Stage 2: independent SIR records from SirModule.
    for sf in &sm.fns {
        lines.push(sir_fn_cert_record(&digest, sf));
    }
    // Stage 3 & 4: independent MIR and ALLOC records from MirModule & ValidatedAlloc.
    for f in &mm.fns {
        let validated = match alloc_fn(&cfg, f).and_then(|r| validate_alloc(&cfg, f, &r)) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("CORR_EXPORT_ERR validate_alloc '{}': {:?}", f.name, e);
                return ExitCode::from(1);
            }
        };
        let res = validated.inner();
        let pwidths: Vec<String> = f.params.iter().map(|(_, w, _)| w.bits().to_string()).collect();
        let pwidths_s = pwidths.join(",");
        let ops_s = mir_ops_cert(f);
        let rs = if f.ret_signed { "true" } else { "false" };
        lines.push(format!(
            "MIR|{}|{}|{}|{}|{}|{}|{}",
            digest, f.name, f.params.len(), pwidths_s, f.ret_width.bits(), rs, ops_s
        ));
        let pregs: Vec<&str> = f
            .params
            .iter()
            .filter_map(|(v, _, _)| {
                hova_regalloc::linear::lookup_loc(&res.assignments, *v).and_then(|l| match l {
                    hova_regalloc::linear::Loc::Phys(r) => {
                        Some(hova_regalloc::linear::phys_reg_name(r))
                    }
                    _ => None,
                })
            })
            .collect();
        lines.push(format!(
            "ALLOC|{}|{}|{}|{}|{}|{}|{}",
            digest,
            f.name,
            f.params.len(),
            pregs.join(","),
            res.spill_slots,
            res.frame_size,
            if cfg.allow_spill { "true" } else { "false" }
        ));
    }

    let payload = lines.join("\n") + "\n";
    if let Err(e) = fs::write(out_path, payload) {
        eprintln!("CORR_EXPORT_ERR write '{}': {}", out_path, e);
        return ExitCode::from(1);
    }
    println!("CORR_EXPORT_OK v=3 digest={} fns={} out={}", digest, mm.fns.len(), out_path);
    ExitCode::SUCCESS
}

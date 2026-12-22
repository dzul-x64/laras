//! Shared real source-to-executable compiler driver (`laras build`).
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

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use laras_encode::elf::{emit_elf64_rel, validate_elf64_rel};
use laras_encode::target::{resolve_target, TargetError};
use laras_ext::{require_authorized, ExtRow};
use laras_frontend::{ast::module_fingerprint, parse_source};
use laras_link::validate_elf64_exec;
use laras_mir::{lower_sir_module_to_mir, validate_mir_module, BASELINE64};
use laras_regalloc::linear::{alloc_fn, validate_alloc, AllocConfig, ValidatedAlloc};
use laras_semantic::check_module;
use laras_sir::{lower_module, validate_sir_module};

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
    pub gen_dir: Option<String>,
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
    let mut gen_dir: Option<String> = None;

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
            "--gen-dir" => {
                i += 1;
                gen_dir = Some(args.get(i).ok_or("missing value for --gen-dir")?.clone());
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

    let source_path = source_path.ok_or("missing <source> argument for laras build")?;
    let output_path = output_path.ok_or("missing -o <output> argument for laras build")?;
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
        gen_dir,
    })
}

fn private_temp_dir(tag: &str) -> Result<PathBuf, String> {
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("laras_build_{}_{}", tag, pid));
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

    // Guard 1b (F06): Validate all destinations BEFORE compilation/writes.
    if let Err(e) = validate_destinations(&opts.source_path, &opts.output_path, opts.report_path.as_deref()) {
        eprintln!("BUILD_ERR dest_conflict: {}", e);
        return ExitCode::from(1);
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

    // F07/R07: Verify emitted .text bytes in the final ELF correspond directly to validated codegen output.
    let opt_requested = opts.opt_mode != "none";
    let opt_executed = opt_requested && opt_stats.proof_status == "theorem_available";
    let opt_transformed = opt_stats.folded_count > 0 || opt_stats.copied_count > 0;
    let opt_noop = opt_executed && !opt_transformed;
    let opt_validated = opt_requested && opt_stats.checker_verified;
    let text_in_elf = !compiled.text.is_empty()
        && exe_bytes.len() >= compiled.text.len()
        && exe_bytes
            .windows(compiled.text.len())
            .any(|w| w == compiled.text.as_slice());
    let opt_emitted = opt_validated && text_in_elf;
    let mut text_h: u64 = 0xcbf29ce484222325;
    for &b in &compiled.text {
        text_h ^= b as u64;
        text_h = text_h.wrapping_mul(0x100000001b3);
    }
    let opt_text_digest = format!("fnv64:{:016x}:len={}", text_h, compiled.text.len());

    let report_text = format!(
        "BUILD_REPORT\nsource={}\nsource_fp={}\ntarget={}\nentry_fn={}\nopt_mode={}\nopt_before_digest={}\nopt_after_digest={}\nopt_proof_status={}\nopt_checker_verified={}\nopt_checked_blocks={}\nopt_requested={}\nopt_executed={}\nopt_noop={}\nopt_transformed={}\nopt_validated={}\nopt_emitted={}\nopt_text_digest={}\nopt_fold_status={}\nopt_fold_count={}\nopt_copy_status={}\nopt_copy_count={}\nfns={}\ntext_bytes={}\nobj_bytes={}\nexe_bytes={}\ne_entry=0x{:x}\ntrap_off={}\nspills={}\nmax_frame={}\npublish_mode=two_stage_prepare_then_rename\ncross_path_atomicity_note=separate_paths_use_prepare_then_rename_use_gen_dir_for_atomic_pointer\noutput={}\n",
        opts.source_path,
        src_fp,
        target.name,
        entry_name,
        opts.opt_mode,
        opt_stats.before_digest,
        opt_stats.after_digest,
        opt_stats.proof_status,
        opt_stats.checker_verified,
        opt_stats.checked_blocks,
        opt_requested,
        opt_executed,
        opt_noop,
        opt_transformed,
        opt_validated,
        opt_emitted,
        opt_text_digest,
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

    // F06: Two-stage prepare-then-commit across ELF and optional report.
    // Neither destination is renamed until ALL stages succeed.
    if let Err(e) = publish_generation_tx(
        &opts.output_path,
        &exe_bytes,
        opts.report_path.as_deref(),
        report_text.as_bytes(),
        opts.gen_dir.as_deref(),
    ) {
        let _ = fs::remove_dir_all(&stage);
        eprintln!("BUILD_ERR publish '{}': {}", opts.output_path, e);
        return ExitCode::from(1);
    }
    let _ = fs::remove_dir_all(&stage);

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
    checker_verified: bool,
    checked_blocks: usize,
}

fn checked_in_width(w: laras_mir::isa::RegWidth, is_signed: bool, val: i128) -> bool {
    match (w, is_signed) {
        (laras_mir::isa::RegWidth::W8, false) => (0..=255).contains(&val),
        (laras_mir::isa::RegWidth::W8, true) => (-128..=127).contains(&val),
        (laras_mir::isa::RegWidth::W16, false) => (0..=65535).contains(&val),
        (laras_mir::isa::RegWidth::W16, true) => (-32768..=32767).contains(&val),
        (laras_mir::isa::RegWidth::W32, false) => (0..=4294967295).contains(&val),
        (laras_mir::isa::RegWidth::W32, true) => (-2147483648..=2147483647).contains(&val),
        (laras_mir::isa::RegWidth::W64, false) => (0..=(u64::MAX as i128)).contains(&val),
        (laras_mir::isa::RegWidth::W64, true) => ((i64::MIN as i128)..=(i64::MAX as i128)).contains(&val),
    }
}

const APPROVED_PROOF_ROOT_SHA256: &str =
    "d60422af6a6470bab061e85a6fa6582419542eb33e7a08ace8774dcbf19296bb";

fn canonical_dest_key(p: &str) -> Result<PathBuf, String> {
    let path = Path::new(p);
    let parent = match path.parent() {
        Some(par) if !par.as_os_str().is_empty() => par,
        _ => Path::new("."),
    };
    let canon_parent = fs::canonicalize(parent)
        .map_err(|e| format!("parent '{}' unavailable: {}", parent.display(), e))?;
    let fname = path
        .file_name()
        .ok_or_else(|| format!("destination '{}' has no file name", p))?;
    Ok(canon_parent.join(fname))
}

fn validate_destinations(
    source_path: &str,
    output_path: &str,
    report_path: Option<&str>,
) -> Result<(), String> {
    let src_canon = fs::canonicalize(source_path)
        .map_err(|e| format!("source '{}' unavailable: {}", source_path, e))?;
    let out_key = canonical_dest_key(output_path)?;
    if out_key == src_canon {
        return Err(format!("output '{}' aliases source '{}'", output_path, source_path));
    }
    let src_meta = fs::metadata(&src_canon).ok();
    let out_meta = fs::metadata(&out_key).ok();
    if let (Some(sm), Some(om)) = (&src_meta, &out_meta) {
        if sm.dev() == om.dev() && sm.ino() == om.ino() {
            return Err(format!("output '{}' hardlink-aliases source '{}'", output_path, source_path));
        }
    }
    if let Some(rp) = report_path {
        let rep_key = canonical_dest_key(rp)?;
        if rep_key == src_canon {
            return Err(format!("report '{}' aliases source '{}'", rp, source_path));
        }
        if rep_key == out_key {
            return Err(format!("report '{}' aliases output '{}'", rp, output_path));
        }
        let rep_meta = fs::metadata(&rep_key).ok();
        if let (Some(rm), Some(sm)) = (&rep_meta, &src_meta) {
            if rm.dev() == sm.dev() && rm.ino() == sm.ino() {
                return Err(format!("report '{}' hardlink-aliases source '{}'", rp, source_path));
            }
        }
        if let (Some(rm), Some(om)) = (&rep_meta, &out_meta) {
            if rm.dev() == om.dev() && rm.ino() == om.ino() {
                return Err(format!("report '{}' hardlink-aliases output '{}'", rp, output_path));
            }
        }
    }
    Ok(())
}

fn stage_exclusive_file(target_path: &str, bytes: &[u8], executable: bool) -> Result<PathBuf, String> {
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
    let stage = parent.join(format!(".laras_stage_{}_{}.tmp", pid, nanos));

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&stage)
        .map_err(|e| format!("create exclusive stage '{}': {}", stage.display(), e))?;
    if let Err(e) = file.write_all(bytes) {
        let _ = fs::remove_file(&stage);
        return Err(format!("write stage: {}", e));
    }
    if let Err(e) = file.sync_all() {
        let _ = fs::remove_file(&stage);
        return Err(format!("sync stage: {}", e));
    }
    drop(file);

    let written = fs::metadata(&stage).map(|m| m.len()).unwrap_or(0);
    if written != bytes.len() as u64 {
        let _ = fs::remove_file(&stage);
        return Err(format!("stage size mismatch: expected {}, got {}", bytes.len(), written));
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
    Ok(stage)
}

fn publish_generation_tx(
    output_path: &str,
    exe_bytes: &[u8],
    report_path: Option<&str>,
    report_bytes: &[u8],
    gen_dir: Option<&str>,
) -> Result<(), String> {
    // Phase 1: Stage ALL destinations exclusively before committing any.
    let exe_stage = stage_exclusive_file(output_path, exe_bytes, true)?;
    let rep_stage = if let Some(rp) = report_path {
        match stage_exclusive_file(rp, report_bytes, false) {
            Ok(s) => Some((rp, s)),
            Err(e) => {
                let _ = fs::remove_file(&exe_stage);
                return Err(format!("stage report '{}': {}", rp, e));
            }
        }
    } else {
        None
    };

    // Optional atomic generation pointer (--gen-dir)
    if let Some(gd) = gen_dir {
        let gd_path = Path::new(gd);
        if let Err(e) = fs::create_dir_all(gd_path) {
            let _ = fs::remove_file(&exe_stage);
            if let Some((_, rs)) = &rep_stage {
                let _ = fs::remove_file(rs);
            }
            return Err(format!("create gen-dir '{}': {}", gd, e));
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let gen_name = format!("gen_{}_{}", std::process::id(), nanos);
        let gen_sub = gd_path.join(&gen_name);
        if let Err(e) = fs::create_dir(&gen_sub) {
            let _ = fs::remove_file(&exe_stage);
            if let Some((_, rs)) = &rep_stage {
                let _ = fs::remove_file(rs);
            }
            return Err(format!("create gen subdir '{}': {}", gen_sub.display(), e));
        }
        let g_exe = gen_sub.join("app.elf").to_string_lossy().into_owned();
        let g_rep = gen_sub.join("build.report").to_string_lossy().into_owned();
        let ge_s = stage_exclusive_file(&g_exe, exe_bytes, true);
        let gr_s = stage_exclusive_file(&g_rep, report_bytes, false);
        match (ge_s, gr_s) {
            (Ok(es), Ok(rs)) => {
                if let Err(e) = fs::rename(&es, &g_exe) {
                    let _ = fs::remove_file(&es);
                    let _ = fs::remove_file(&rs);
                    let _ = fs::remove_file(&exe_stage);
                    if let Some((_, rs2)) = &rep_stage {
                        let _ = fs::remove_file(rs2);
                    }
                    return Err(format!("rename gen exe stage: {}", e));
                }
                if let Err(e) = fs::rename(&rs, &g_rep) {
                    let _ = fs::remove_file(&rs);
                    let _ = fs::remove_file(&g_exe);
                    let _ = fs::remove_file(&exe_stage);
                    if let Some((_, rs2)) = &rep_stage {
                        let _ = fs::remove_file(rs2);
                    }
                    return Err(format!("rename gen report stage: {}", e));
                }
                let tmp_link = gd_path.join(format!(".current_tmp_{}", nanos));
                let cur_link = gd_path.join("current");
                if let Err(e) = std::os::unix::fs::symlink(&gen_name, &tmp_link) {
                    let _ = fs::remove_file(&exe_stage);
                    if let Some((_, rs2)) = &rep_stage {
                        let _ = fs::remove_file(rs2);
                    }
                    return Err(format!("symlink gen current: {}", e));
                }
                if let Err(e) = fs::rename(&tmp_link, &cur_link) {
                    let _ = fs::remove_file(&tmp_link);
                    let _ = fs::remove_file(&exe_stage);
                    if let Some((_, rs2)) = &rep_stage {
                        let _ = fs::remove_file(rs2);
                    }
                    return Err(format!("swap gen current: {}", e));
                }
            }
            (ge, gr) => {
                if let Ok(es) = ge { let _ = fs::remove_file(es); }
                if let Ok(rs) = gr { let _ = fs::remove_file(rs); }
                let _ = fs::remove_dir_all(&gen_sub);
                let _ = fs::remove_file(&exe_stage);
                if let Some((_, rs2)) = &rep_stage {
                    let _ = fs::remove_file(rs2);
                }
                return Err(String::from("failed staging generation directory"));
            }
        }
    }

    // Phase 2: Commit staged files.
    if let Err(e) = fs::rename(&exe_stage, Path::new(output_path)) {
        let _ = fs::remove_file(&exe_stage);
        if let Some((_, rs)) = &rep_stage {
            let _ = fs::remove_file(rs);
        }
        return Err(format!("rename exe stage: {}", e));
    }
    if let Some((rp, rs)) = rep_stage {
        if let Err(e) = fs::rename(&rs, Path::new(rp)) {
            let _ = fs::remove_file(&rs);
            return Err(format!("rename report stage: {}", e));
        }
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
/// (defeating joint substitution of `LARAS_PROOF_DIR` + `LARAS_PROOF_ROOT`).
pub fn check_opt_proof_status() -> &'static str {
    let proof_dir = std::env::var("LARAS_PROOF_DIR")
        .unwrap_or_else(|_| String::from("formal/.lake/build/lib/lean"));
    let root_manifest = std::env::var("LARAS_PROOF_ROOT")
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

fn resolve_opt_check_path() -> PathBuf {
    let base = if let Ok(dir) = std::env::var("LARAS_PROOF_DIR") {
        PathBuf::from(dir)
    } else {
        PathBuf::from("formal/.lake/build/lib/lean")
    };
    base.parent()
        .and_then(|p| p.parent())
        .map(|p| p.join("bin/opt_check"))
        .unwrap_or_else(|| PathBuf::from("formal/.lake/build/bin/opt_check"))
}

fn serialize_mir_instr_for_opt_check(ins: &laras_mir::ir::MirInstr) -> String {
    use laras_mir::ir::MirInstr;
    match ins {
        MirInstr::MovImm { dst, w, val, .. } => format!("movi:{}:{}:{}", dst, w.bits(), val),
        MirInstr::Mov { dst, src, w, .. } => format!("mov:{}:{}:{}", dst, src, w.bits()),
        MirInstr::Add { dst, lhs, rhs, w, is_signed, must_consume_flags, .. } => {
            format!("bin:add:{}:{}:{}:{}:{}:{}", dst, lhs, rhs, w.bits(), is_signed, must_consume_flags)
        }
        MirInstr::Sub { dst, lhs, rhs, w, is_signed, must_consume_flags, .. } => {
            format!("bin:sub:{}:{}:{}:{}:{}:{}", dst, lhs, rhs, w.bits(), is_signed, must_consume_flags)
        }
        MirInstr::Imul { dst, lhs, rhs, w, is_signed, must_consume_flags, .. } => {
            format!("bin:mul:{}:{}:{}:{}:{}:{}", dst, lhs, rhs, w.bits(), is_signed, must_consume_flags)
        }
        MirInstr::Rem { dst, lhs, rhs, w, is_signed, must_consume_flags, .. } => {
            format!("bin:rem:{}:{}:{}:{}:{}:{}", dst, lhs, rhs, w.bits(), is_signed, must_consume_flags)
        }
        MirInstr::Div { dst, lhs, rhs, w, is_signed, must_consume_flags, .. } => {
            format!("bin:div:{}:{}:{}:{}:{}:{}", dst, lhs, rhs, w.bits(), is_signed, must_consume_flags)
        }
        MirInstr::BitAnd { dst, lhs, rhs, w, is_signed, .. } => {
            format!("bin:and:{}:{}:{}:{}:{}", dst, lhs, rhs, w.bits(), is_signed)
        }
        MirInstr::BitOr { dst, lhs, rhs, w, is_signed, .. } => {
            format!("bin:or:{}:{}:{}:{}:{}", dst, lhs, rhs, w.bits(), is_signed)
        }
        MirInstr::BitXor { dst, lhs, rhs, w, is_signed, .. } => {
            format!("bin:xor:{}:{}:{}:{}:{}", dst, lhs, rhs, w.bits(), is_signed)
        }
        MirInstr::BitNot { dst, src, w, is_signed, .. } => {
            format!("other:bnot:{}:{}:{}:{}", dst, src, w.bits(), is_signed)
        }
        MirInstr::LogNot { dst, src, .. } => {
            format!("other:lnot:{}:{}", dst, src)
        }
        MirInstr::Neg { dst, src, w, is_signed, must_consume_flags, .. } => {
            format!("other:neg:{}:{}:{}:{}:{}", dst, src, w.bits(), is_signed, must_consume_flags)
        }
        MirInstr::Shl { dst, lhs, rhs, w, is_signed, must_consume_flags, .. } => {
            format!("bin:shl:{}:{}:{}:{}:{}:{}", dst, lhs, rhs, w.bits(), is_signed, must_consume_flags)
        }
        MirInstr::Shr { dst, lhs, rhs, w, is_signed, must_consume_flags, .. } => {
            format!("bin:shr:{}:{}:{}:{}:{}:{}", dst, lhs, rhs, w.bits(), is_signed, must_consume_flags)
        }
        MirInstr::Cast { dst, src, src_w, src_signed, dst_w, dst_signed, must_consume_flags, .. } => {
            format!("other:cast:{}:{}:{}:{}:{}:{}:{}", dst, src, src_w.bits(), src_signed, dst_w.bits(), dst_signed, must_consume_flags)
        }
        MirInstr::Call { dst, callee, args, .. } => {
            let arg_s: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let dst_s = dst.map(|d| d.to_string()).unwrap_or_else(|| String::from("_"));
            format!("other:call:{}:{}:{}", dst_s, callee, arg_s.join(","))
        }
        MirInstr::Cmp { lhs, rhs, w, .. } => format!("other:cmp_{}:{}:{}", w.bits(), lhs, rhs),
        MirInstr::Test { src, w, .. } => format!("other:test_{}:{}", w.bits(), src),
        MirInstr::Setcc { dst, cc, .. } => format!("other:setcc_{}:{}", cc.as_str(), dst),
        MirInstr::Avx2Vadd { dst, lhs, rhs, .. } => format!("other:avx2:{}:{}:{}", dst, lhs, rhs),
        MirInstr::AddrOfLocal { dst, obj_id, .. } => format!("mem:lea:{}:{}", dst, obj_id),
        MirInstr::AddrOfGlobal { dst, sym, .. } => format!("mem:leag:{}:{}", dst, sym),
        MirInstr::LoadMem { dst, addr, offset, w, is_signed, .. } => {
            format!("mem:ld:{}:{}:{}:{}:{}", dst, addr, offset, w.bits(), is_signed)
        }
        MirInstr::StoreMem { addr, offset, src, w, .. } => {
            format!("mem:st:{}:{}:{}:{}", addr, offset, src, w.bits())
        }
        MirInstr::Syscall { dst, num, args, .. } => {
            format!(
                "syscall:{}:{}:{},{},{},{},{},{}",
                dst, num, args[0], args[1], args[2], args[3], args[4], args[5]
            )
        }
    }
}

fn serialize_mir_block_for_opt_check(bb: &laras_mir::ir::MirBlock) -> String {
    bb.instrs
        .iter()
        .map(serialize_mir_instr_for_opt_check)
        .collect::<Vec<_>>()
        .join(";")
}

fn invoke_opt_check_on_pairs(mode: &str, pairs: &[(String, String)]) -> Result<usize, &'static str> {
    let checker = resolve_opt_check_path();
    let stage = private_temp_dir("optcheck").map_err(|_| "invalid_proof")?;
    let mut checked = 0usize;
    for (idx, (before, after)) in pairs.iter().enumerate() {
        let cert_path = stage.join(format!("block_{}.cert", idx));
        let cert_body = format!("MODE|{}\nBEFORE|{}\nAFTER|{}\n", mode, before, after);
        if fs::write(&cert_path, cert_body.as_bytes()).is_err() {
            let _ = fs::remove_dir_all(&stage);
            return Err("invalid_proof");
        }
        let out = Command::new(&checker).arg(&cert_path).output();
        match out {
            Ok(o) if o.status.success() => {
                let stdout = String::from_utf8_lossy(&o.stdout);
                if !stdout.contains("OPT_CHECK_OK") {
                    let _ = fs::remove_dir_all(&stage);
                    return Err("invalid_proof");
                }
                checked += 1;
            }
            _ => {
                let _ = fs::remove_dir_all(&stage);
                return Err("checker_rejected");
            }
        }
    }
    let _ = fs::remove_dir_all(&stage);
    Ok(checked)
}

fn apply_verified_mir_opt(mm: &mut laras_mir::ir::MirModule, mode: &str) -> OptStats {
    use laras_mir::ir::{format_mir_module, MirInstr};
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
            checker_verified: false,
            checked_blocks: 0,
        };
    }

    let before_blocks: Vec<String> = if want_fold || want_copy {
        mm.fns
            .iter()
            .flat_map(|f| f.blocks.iter().map(serialize_mir_block_for_opt_check))
            .collect()
    } else {
        Vec::new()
    };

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
                        | MirInstr::Imul { dst, lhs, rhs, .. }
                        | MirInstr::Rem { dst, lhs, rhs, .. }
                        | MirInstr::Div { dst, lhs, rhs, .. }
                        | MirInstr::BitAnd { dst, lhs, rhs, .. }
                        | MirInstr::BitOr { dst, lhs, rhs, .. }
                        | MirInstr::BitXor { dst, lhs, rhs, .. }
                        | MirInstr::Shl { dst, lhs, rhs, .. }
                        | MirInstr::Shr { dst, lhs, rhs, .. } => {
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
                        MirInstr::BitNot { dst, src, .. }
                        | MirInstr::LogNot { dst, src, .. }
                        | MirInstr::Neg { dst, src, .. }
                        | MirInstr::Cast { dst, src, .. } => {
                            if let Some(&r) = aliases.get(src) {
                                if r != *src {
                                    *src = r;
                                    copied_count += 1;
                                }
                            }
                            aliases.retain(|_, v| *v != *dst);
                            aliases.remove(dst);
                        }
                        MirInstr::Call { dst, args, .. } => {
                            for a in args.iter_mut() {
                                if let Some(&r) = aliases.get(a) {
                                    if r != *a {
                                        *a = r;
                                        copied_count += 1;
                                    }
                                }
                            }
                            if let Some(d) = dst {
                                aliases.retain(|_, v| *v != *d);
                                aliases.remove(d);
                            }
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
                        MirInstr::Setcc { dst, .. }
                        | MirInstr::Rem { dst, .. }
                        | MirInstr::Div { dst, .. }
                        | MirInstr::BitAnd { dst, .. }
                        | MirInstr::BitOr { dst, .. }
                        | MirInstr::BitXor { dst, .. }
                        | MirInstr::BitNot { dst, .. }
                        | MirInstr::LogNot { dst, .. }
                        | MirInstr::Neg { dst, .. }
                        | MirInstr::Shl { dst, .. }
                        | MirInstr::Shr { dst, .. }
                        | MirInstr::Cast { dst, .. } => {
                            consts.remove(dst);
                        }
                        MirInstr::Call { dst: Some(d), .. } => {
                            consts.remove(d);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    let after_digest = fnv1a_hex(&format_mir_module(mm));
    let (final_proof_status, checker_verified, checked_blocks) = if want_fold || want_copy {
        let after_blocks: Vec<String> = mm
            .fns
            .iter()
            .flat_map(|f| f.blocks.iter().map(serialize_mir_block_for_opt_check))
            .collect();
        if before_blocks.len() != after_blocks.len() {
            ("block_count_mismatch", false, 0)
        } else {
            let pairs: Vec<(String, String)> = before_blocks.into_iter().zip(after_blocks).collect();
            match invoke_opt_check_on_pairs(mode, &pairs) {
                Ok(n) => ("theorem_available", true, n),
                Err(err_status) => (err_status, false, 0),
            }
        }
    } else {
        (proof_status, false, 0)
    };

    let fold_status = if !want_fold {
        "disabled"
    } else if !checker_verified {
        final_proof_status
    } else if folded_count > 0 {
        "applied_transformed"
    } else {
        "applied_noop"
    };
    let copy_status = if !want_copy {
        "disabled"
    } else if !checker_verified {
        final_proof_status
    } else if copied_count > 0 {
        "applied_transformed"
    } else {
        "applied_noop"
    };

    OptStats {
        before_digest,
        after_digest,
        proof_status: final_proof_status,
        fold_status,
        copy_status,
        folded_count,
        copied_count,
        checker_verified,
        checked_blocks,
    }
}

fn mir_ops_cert(f: &laras_mir::ir::MirFn) -> String {
    use laras_mir::ir::{MirInstr, MirTerm};
    use std::collections::BTreeMap;
    let mut vreg_tags: BTreeMap<usize, String> = BTreeMap::new();
    for (idx, (v, _, _)) in f.params.iter().enumerate() {
        vreg_tags.insert(*v, format!("p{}", idx));
    }
    let get_tag = |m: &BTreeMap<usize, String>, v: usize| -> String {
        m.get(&v).cloned().unwrap_or_else(|| format!("v{}", v))
    };
    let mut tmp_ord = 0usize;
    let mut parts: Vec<String> = Vec::new();
    for b in &f.blocks {
        for ins in &b.instrs {
            let (kind, w, otag) = match ins {
                MirInstr::Add { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("add", w.bits(), t)
                }
                MirInstr::Sub { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("sub", w.bits(), t)
                }
                MirInstr::Imul { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("mul", w.bits(), t)
                }
                MirInstr::Rem { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("rem", w.bits(), t)
                }
                MirInstr::Div { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("div", w.bits(), t)
                }
                MirInstr::BitAnd { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("and", w.bits(), t)
                }
                MirInstr::BitOr { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("or", w.bits(), t)
                }
                MirInstr::BitXor { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("xor", w.bits(), t)
                }
                MirInstr::BitNot { dst, src, w, .. } => {
                    let t = get_tag(&vreg_tags, *src);
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("bnot", w.bits(), t)
                }
                MirInstr::LogNot { dst, src, .. } => {
                    let t = get_tag(&vreg_tags, *src);
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("lnot", 8, t)
                }
                MirInstr::Neg { dst, src, w, .. } => {
                    let t = get_tag(&vreg_tags, *src);
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("neg", w.bits(), t)
                }
                MirInstr::Shl { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("shl", w.bits(), t)
                }
                MirInstr::Shr { dst, lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("shr", w.bits(), t)
                }
                MirInstr::Cast { dst, src, dst_w, .. } => {
                    let t = get_tag(&vreg_tags, *src);
                    vreg_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
                    ("cast", dst_w.bits(), t)
                }
                MirInstr::Call { dst, callee, args, .. } => {
                    let t = format!("{}:{}", callee, args.len());
                    if let Some(d) = dst {
                        vreg_tags.insert(*d, format!("tmp_{}", tmp_ord));
                        tmp_ord += 1;
                    }
                    ("call", 64, t)
                }
                MirInstr::Cmp { lhs, rhs, w, .. } => {
                    let t = format!("{},{}", get_tag(&vreg_tags, *lhs), get_tag(&vreg_tags, *rhs));
                    tmp_ord += 1;
                    ("cmp", w.bits(), t)
                }
                MirInstr::Test { w, .. } => ("test", w.bits(), String::from("none")),
                MirInstr::Mov { dst, src, w, .. } => {
                    let src_tag = get_tag(&vreg_tags, *src);
                    vreg_tags.insert(*dst, src_tag);
                    ("mov", w.bits(), String::from("none"))
                }
                MirInstr::MovImm { dst, val, w, .. } => {
                    vreg_tags.insert(*dst, format!("lit_{}", val));
                    ("mov", w.bits(), String::from("none"))
                }
                MirInstr::Setcc { dst, .. } => {
                    vreg_tags.insert(*dst, format!("t_{}", dst));
                    ("setcc", 8, String::from("none"))
                }
                MirInstr::Avx2Vadd { .. } => ("avx2", 256, String::from("none")),
                MirInstr::AddrOfLocal { dst, obj_id, .. } => {
                    vreg_tags.insert(*dst, format!("t_{}", dst));
                    ("lea", 64, format!("obj_{}", obj_id))
                }
                MirInstr::AddrOfGlobal { dst, sym, .. } => {
                    vreg_tags.insert(*dst, format!("t_{}", dst));
                    ("leag", 64, sym.clone())
                }
                MirInstr::LoadMem { dst, addr, offset, w, .. } => {
                    vreg_tags.insert(*dst, format!("t_{}", dst));
                    ("ld", w.bits(), format!("a_{}_o_{}", addr, offset))
                }
                MirInstr::StoreMem { addr, offset, w, .. } => {
                    ("st", w.bits(), format!("a_{}_o_{}", addr, offset))
                }
                MirInstr::Syscall { dst, num, .. } => {
                    vreg_tags.insert(*dst, format!("t_{}", dst));
                    ("syscall", 64, format!("n_{}", num))
                }
            };
            parts.push(format!("{}:{}:{}:none:{}", b.id, kind, w, otag));
        }
        let (tkind, tfc) = match &b.term {
            MirTerm::Jmp { .. } => ("jmp", "none"),
            MirTerm::Jcc { cc, .. } => (
                "branch",
                match cc {
                    laras_mir::isa::CondCode::Carry => "carry",
                    laras_mir::isa::CondCode::Overflow => "overflow",
                    laras_mir::isa::CondCode::Eq => "eq",
                    laras_mir::isa::CondCode::Ne => "ne",
                    _ => "cmp",
                },
            ),
            MirTerm::Ret { .. } => ("ret", "none"),
            MirTerm::Trap { .. } => ("trap", "overflow"),
            MirTerm::RawExit { .. } => ("rawexit", "none"),
        };
        parts.push(format!("{}:{}:{}:{}:none", b.id, tkind, f.ret_width.bits(), tfc));
    }
    parts.join(";")
}

fn scalar_width_bits(ty: laras_frontend::ScalarType) -> u32 {
    laras_mir::isa::RegWidth::of_scalar(ty).bits()
}

fn scalar_is_signed(ty: laras_frontend::ScalarType) -> bool {
    laras_semantic::types::is_signed(ty)
}

fn ast_expr_op_kinds(
    e: &laras_frontend::Expr,
    pmap: &std::collections::BTreeMap<String, String>,
    tmp_ord: &mut usize,
    out: &mut Vec<(&'static str, String)>,
) -> String {
    use laras_frontend::{BinOp, Expr};
    match e {
        Expr::BinOp(op, l, r) => {
            let lt = ast_expr_op_kinds(l, pmap, tmp_ord, out);
            let rt = ast_expr_op_kinds(r, pmap, tmp_ord, out);
            let otag = format!("{},{}", lt, rt);
            let me = format!("tmp_{}", *tmp_ord);
            *tmp_ord += 1;
            match op {
                BinOp::Add => out.push(("add", otag)),
                BinOp::Sub => out.push(("sub", otag)),
                BinOp::Mul => out.push(("mul", otag)),
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    out.push(("cmp", otag))
                }
                _ => out.push(("op", otag)),
            }
            me
        }
        Expr::UnOp(_, inner) => ast_expr_op_kinds(inner, pmap, tmp_ord, out),
        Expr::Cast(inner, ty) => {
            let itag = ast_expr_op_kinds(inner, pmap, tmp_ord, out);
            format!("{}_cast_{}", itag, ty.as_str())
        }
        Expr::Call(callee, args) => {
            let mut atags: Vec<String> = Vec::new();
            for a in args {
                atags.push(ast_expr_op_kinds(a, pmap, tmp_ord, out));
            }
            let otag = if atags.len() == 2 {
                format!("{},{}", atags[0], atags[1])
            } else {
                String::from("none")
            };
            let me = format!("tmp_{}", *tmp_ord);
            if callee.last().map(|s| s.as_str()) == Some("add") {
                *tmp_ord += 1;
                out.push(("add", otag));
            } else if callee.last().map(|s| s.as_str()) == Some("sub") {
                *tmp_ord += 1;
                out.push(("sub", otag));
            } else if callee.last().map(|s| s.as_str()) == Some("mul") {
                *tmp_ord += 1;
                out.push(("mul", otag));
            }
            me
        }
        Expr::IntLit(n) => format!("lit_{}", n),
        Expr::BoolLit(b) => format!("bool_{}", b),
        Expr::Var(name) => pmap.get(name).cloned().unwrap_or_else(|| format!("l_{}", name)),
        _ => String::from("v3_expr"),
    }
}

fn ast_stmt_op_kinds(
    s: &laras_frontend::Stmt,
    pmap: &mut std::collections::BTreeMap<String, String>,
    tmp_ord: &mut usize,
    out: &mut Vec<(&'static str, String)>,
) {
    use laras_frontend::Stmt;
    match s {
        Stmt::Decl { name, init: Some(e), .. } => {
            let rhs = ast_expr_op_kinds(e, pmap, tmp_ord, out);
            pmap.insert(name.clone(), rhs);
        }
        Stmt::Assign { name, op, val, .. } => {
            let vt = ast_expr_op_kinds(val, pmap, tmp_ord, out);
            let tgt = pmap.get(name).cloned().unwrap_or_else(|| format!("l_{}", name));
            let otag = format!("{},{}", tgt, vt);
            match op {
                laras_frontend::AssignOp::AddAssign => {
                    out.push(("add", otag));
                    pmap.insert(name.clone(), format!("tmp_{}", *tmp_ord));
                    *tmp_ord += 1;
                }
                laras_frontend::AssignOp::SubAssign => {
                    out.push(("sub", otag));
                    pmap.insert(name.clone(), format!("tmp_{}", *tmp_ord));
                    *tmp_ord += 1;
                }
                laras_frontend::AssignOp::MulAssign => {
                    out.push(("mul", otag));
                    pmap.insert(name.clone(), format!("tmp_{}", *tmp_ord));
                    *tmp_ord += 1;
                }
                _ => {
                    pmap.insert(name.clone(), vt);
                }
            }
        }
        Stmt::Return(Some(e)) => {
            let _ = ast_expr_op_kinds(e, pmap, tmp_ord, out);
            out.push(("ret", String::from("none")));
        }
        Stmt::Return(None) => out.push(("ret", String::from("none"))),
        Stmt::If { branches, else_body } => {
            for (c, body) in branches {
                let _ = ast_expr_op_kinds(c, pmap, tmp_ord, out);
                out.push(("branch", String::from("none")));
                for st in body {
                    ast_stmt_op_kinds(st, pmap, tmp_ord, out);
                }
            }
            if let Some(eb) = else_body {
                for st in eb {
                    ast_stmt_op_kinds(st, pmap, tmp_ord, out);
                }
            }
        }
        Stmt::While { cond, body } => {
            let _ = ast_expr_op_kinds(cond, pmap, tmp_ord, out);
            out.push(("branch", String::from("none")));
            for st in body {
                ast_stmt_op_kinds(st, pmap, tmp_ord, out);
            }
        }
        Stmt::Call { args, .. } => {
            for a in args {
                let _ = ast_expr_op_kinds(a, pmap, tmp_ord, out);
            }
        }
        _ => {}
    }
}

fn ast_fn_cert_record(digest: &str, f: &laras_frontend::FnDecl) -> String {
    let mut pmap: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    for (idx, p) in f.params.iter().enumerate() {
        pmap.insert(p.name.clone(), format!("p{}", idx));
    }
    let pwidths: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            p.ty.as_scalar()
                .map(scalar_width_bits)
                .unwrap_or(64)
                .to_string()
        })
        .collect();
    let ret_ty = f
        .ret_ty
        .as_ref()
        .and_then(|t| t.as_scalar())
        .unwrap_or(laras_frontend::ScalarType::Void);
    let ret_w = scalar_width_bits(ret_ty);
    let ret_s = if scalar_is_signed(ret_ty) { "true" } else { "false" };
    let mut kinds: Vec<(&'static str, String)> = Vec::new();
    let mut tmp_ord = 0usize;
    for st in &f.body {
        ast_stmt_op_kinds(st, &mut pmap, &mut tmp_ord, &mut kinds);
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

fn sir_fn_cert_record(digest: &str, sf: &laras_sir::ir::SirFn) -> String {
    use laras_frontend::BinOp;
    use laras_sir::ir::{SirInstr, SirTerm};
    use std::collections::BTreeMap;
    let mut slot_tags: BTreeMap<usize, String> = BTreeMap::new();
    for (idx, (s, _)) in sf.params.iter().enumerate() {
        slot_tags.insert(*s, format!("p{}", idx));
    }
    let get_tag = |m: &BTreeMap<usize, String>, s: usize| -> String {
        m.get(&s).cloned().unwrap_or_else(|| format!("s{}", s))
    };
    let pwidths: Vec<String> = sf
        .params
        .iter()
        .map(|(_, ty)| scalar_width_bits(*ty).to_string())
        .collect();
    let ret_w = scalar_width_bits(sf.ret_ty);
    let ret_s = if scalar_is_signed(sf.ret_ty) { "true" } else { "false" };
    let mut tmp_ord = 0usize;
    let mut parts: Vec<String> = Vec::new();
    for b in &sf.blocks {
        for ins in &b.instrs {
            let (kind, w, otag) = match ins {
                SirInstr::WrapBin { dst, op_name, lhs, rhs, ty, .. } => {
                    let t = format!("{},{}", get_tag(&slot_tags, *lhs), get_tag(&slot_tags, *rhs));
                    slot_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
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
                    slot_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                    tmp_ord += 1;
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
                SirInstr::Copy { dst, src, .. } => {
                    let src_tag = get_tag(&slot_tags, *src);
                    slot_tags.insert(*dst, src_tag);
                    (
                        "mov",
                        scalar_width_bits(sf.slot_type(*dst).unwrap_or(laras_frontend::ScalarType::I64)),
                        String::from("none"),
                    )
                }
                SirInstr::BitNot { dst, ty, .. } => {
                    slot_tags.insert(*dst, format!("t_{}", dst));
                    ("op", scalar_width_bits(*ty), String::from("none"))
                }
                SirInstr::LogNot { dst, .. } => {
                    slot_tags.insert(*dst, format!("t_{}", dst));
                    ("op", 8, String::from("none"))
                }
                SirInstr::Call { dst, .. } => {
                    if let Some(d) = dst {
                        slot_tags.insert(*d, format!("t_{}", d));
                    }
                    ("call", ret_w, String::from("none"))
                }
                SirInstr::AddrOfLocal { dst, obj_id, .. } => {
                    slot_tags.insert(*dst, format!("t_{}", dst));
                    ("lea", 64, format!("obj_{}", obj_id))
                }
                SirInstr::AddrOfGlobal { dst, sym, .. } => {
                    slot_tags.insert(*dst, format!("t_{}", dst));
                    ("leag", 64, sym.clone())
                }
                SirInstr::LoadMem { dst, addr, offset, ty, .. } => {
                    slot_tags.insert(*dst, format!("t_{}", dst));
                    ("ld", scalar_width_bits(*ty), format!("a_{}_o_{}", addr, offset))
                }
                SirInstr::StoreMem { addr, offset, ty, .. } => {
                    ("st", scalar_width_bits(*ty), format!("a_{}_o_{}", addr, offset))
                }
                SirInstr::Syscall { dst, num, .. } => {
                    slot_tags.insert(*dst, format!("t_{}", dst));
                    ("syscall", 64, format!("n_{}", num))
                }
            };
            parts.push(format!("{}:{}:{}:none:{}", b.id, kind, w, otag));
        }
        match &b.term {
            SirTerm::Goto { .. } => parts.push(format!("{}:jmp:{}:none:none", b.id, ret_w)),
            SirTerm::Branch { .. } => parts.push(format!("{}:branch:{}:ne:none", b.id, ret_w)),
            SirTerm::CheckedBin { dst, op, lhs, rhs, op_ty, .. } => {
                let t = format!("{},{}", get_tag(&slot_tags, *lhs), get_tag(&slot_tags, *rhs));
                slot_tags.insert(*dst, format!("tmp_{}", tmp_ord));
                tmp_ord += 1;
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
                slot_tags.insert(*dst, format!("t_{}", dst));
                parts.push(format!("{}:sub:{}:none:none", b.id, scalar_width_bits(*ty)));
                parts.push(format!("{}:branch:{}:overflow:none", b.id, ret_w));
            }
            SirTerm::CheckedCast { dst, src, dst_ty, .. } => {
                use laras_frontend::ScalarType;
                let src_ty = sf.slot_type(*src).unwrap_or(*dst_ty);
                slot_tags.insert(*dst, format!("{}_cast_{}", get_tag(&slot_tags, *src), dst_ty.as_str()));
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
            SirTerm::CheckedBounds { .. } => {
                parts.push(format!("{}:bounds:64:geu:none", b.id))
            }
            SirTerm::CheckedSlice { .. } => {
                parts.push(format!("{}:slice:64:gtu:none", b.id))
            }
            SirTerm::CheckedOrigin { .. } => {
                parts.push(format!("{}:origin:64:ne:none", b.id))
            }
            SirTerm::RawExit { .. } => {
                parts.push(format!("{}:rawexit:64:none:none", b.id))
            }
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
        eprintln!("usage: laras export-correspondence <source.laras> <out.cert>");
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
        if let laras_frontend::Item::Fn(fd) = item {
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
                laras_regalloc::linear::lookup_loc(&res.assignments, *v).and_then(|l| match l {
                    laras_regalloc::linear::Loc::Phys(r) => {
                        Some(laras_regalloc::linear::phys_reg_name(r))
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

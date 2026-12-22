mod alpha;
mod codegen;
mod diag;
mod driver;
mod manifest;
mod project;
mod runner;
mod sysroot;
mod v05;
mod v06;

use std::env;
use std::fs;
use std::process::ExitCode;

use laras_frontend::{ast::module_fingerprint, format_module, parse_source, ScalarType};
use laras_mir::{
    eval_mir_fn, format_mir_module, lower_sir_module_to_mir, validate_mir_module, BASELINE64,
};
use laras_semantic::{check_module, eval_fn, in_range, Val};
use laras_sir::{eval_sir_fn, format_sir_module, lower_module, validate_sir_module};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn usage_text() -> String {
    let mut s = String::new();
    s.push_str("usage:\n");
    s.push_str("  laras --version\n");
    s.push_str("  laras --help\n");
    s.push_str("  laras new <dir> [--sysroot <dir>]        create a project (laras.toml)\n");
    s.push_str("  laras run [<file.laras>|<dir>|<manifest>] [--sysroot <dir>] [-- <args>]\n");
    s.push_str("  laras build [<dir>|<manifest>] [-o <output>] [--sysroot <dir>]\n");
    s.push_str("  laras lock [<laras.mod|laras.toml>] [--sysroot <dir>]\n");
    s.push_str("  laras check-syntax <file>\n");
    s.push_str("  laras ast <file>\n");
    s.push_str("  laras fmt <file> [--check]\n");
    s.push_str("  laras fmt <file> --profile 0.6 [--check]\n");
    s.push_str("  laras explain <CODE>\n");
    s.push_str("  laras check <file>\n");
    s.push_str("  laras eval <file> <fn> [arg1,arg2,...]\n");
    s.push_str("  laras emit-sir <file>\n");
    s.push_str("  laras eval-sir <file> <fn> [arg1,arg2,...]\n");
    s.push_str("  laras emit-mir <file>\n");
    s.push_str("  laras build <file> -o <output> [--fn <name>] [--args a,b,...] [--target baseline64] [--opt none|fold|copy|all] [--no-spill] [--feature <feat>] [--report <path>]\n");
    s.push_str("  laras report <file>\n");
    s.push_str("  laras check-project <laras.mod> [--sysroot <dir>] [--diagnostic-format json]\n");
    s.push_str("  laras build-project <laras.mod> [--sysroot <dir>] -o <output> [--diagnostic-format json]\n");
    s.push_str("  laras check-policies\n");
    s.push_str("  [LEGACY RESEARCH FIXTURE] laras emit-runnable <out.o> <a> <b>\n");
    s.push_str("  [LEGACY RESEARCH FIXTURE] laras verify-runnable <exe> <a> <b>\n");
    s
}

fn usage() {
    eprint!("{}", usage_text());
}

fn run_fmt_v06(args: &[String]) -> ExitCode {
    let Some(file) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    let mut check = false;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--check" => {
                check = true;
                i += 1;
            }
            "--profile" => {
                if args.get(i + 1).map(String::as_str) != Some("0.6") {
                    eprintln!("PROJECT_ERR CLI: unsupported fmt profile");
                    return ExitCode::from(2);
                }
                i += 2;
            }
            other => {
                eprintln!("PROJECT_ERR CLI: unexpected fmt argument '{}'", other);
                return ExitCode::from(2);
            }
        }
    }
    let src = match fs::read_to_string(file) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error reading {}: {}", file, e);
            return ExitCode::from(2);
        }
    };
    let canon = project::CanonicalModId {
        pkg: String::from("root"),
        segments: vec![String::from("app")],
    };
    let m = match v06::parse_v6_source("app", canon, &src) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{}", e.msg);
            return ExitCode::from(e.rc);
        }
    };
    let formatted = v06::format_v6_mod(&m);
    if check {
        if formatted == src {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        }
    } else {
        print!("{}", formatted);
        ExitCode::SUCCESS
    }
}

fn parse_arg_val(ty: ScalarType, s: &str) -> Option<Val> {
    if ty == ScalarType::Bool {
        return match s {
            "true" => Some(Val::Bool(true)),
            "false" => Some(Val::Bool(false)),
            _ => None,
        };
    }
    let v: i128 = s.parse().ok()?;
    if in_range(ty, v) {
        Some(Val::Int(ty, v))
    } else {
        None
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() >= 2 {
        match args[1].as_str() {
            "--version" | "-V" => {
                println!("laras {}", VERSION);
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                print!("{}", usage_text());
                return ExitCode::SUCCESS;
            }
            "new" => return alpha::run_new(&args[2..]),
            "lock" => return alpha::run_lock(&args[2..]),
            "run" => return runner::run_run(&args[2..]),
            _ => {}
        }
    }
    if args.len() >= 2 && args[1] == "build" {
        // Keep the old single-file research surface when it is addressed with
        // its own flags; otherwise `build` is the project flow.
        let old_surface = args.get(2).map_or(false, |a| a.ends_with(".laras"))
            && args.iter().any(|a| {
                matches!(
                    a.as_str(),
                    "-o" | "--fn"
                        | "--args"
                        | "--opt"
                        | "--target"
                        | "--feature"
                        | "--report"
                        | "--no-spill"
                )
            });
        if old_surface {
            return driver::run_build(&args[2..]);
        }
        return runner::run_build(&args[2..]);
    }
    if args.len() >= 2 && args[1] == "check-project" {
        return project::run_check_project(&args[2..]);
    }
    if args.len() >= 2 && args[1] == "build-project" {
        return project::run_build_project(&args[2..]);
    }
    if args.len() >= 2 && args[1] == "emit-c" {
        return v05::run_emit_c(&args[2..]);
    }
    if args.len() >= 2 && args[1] == "export-correspondence" {
        return driver::run_export_correspondence(&args[2..]);
    }
    if args.len() >= 2 && args[1] == "check-policies" {
        use laras_abi::{check_cache_valid, check_qualified_call, AbiError, AbiType, CacheEntry, FnSig};
        use laras_ext::{check_atomic_load_order, check_simd_lane, require_authorized, ExtRow, MemOrder};
        use laras_memory::{check_read, MemError, MemObj, Ptr};
        use laras_opt::{eval, fold_const, prop_copy, Expr, OptResult};
        use laras_unsafe_check::{validate_op, Effect, PrivilegeLevel, UnsafeError};

        // M09 ABI drift & cache invalidation
        let s1 = FnSig {
            module_name: String::from("math"),
            fn_name: String::from("add"),
            params: vec![AbiType::U64, AbiType::U64],
            ret: AbiType::U64,
            is_public: true,
            is_foreign: false,
            has_foreign_contract: false,
        };
        let mut s_drift = s1.clone();
        s_drift.ret = AbiType::I64;
        assert_eq!(check_qualified_call(&s1, &s1), Ok(()));
        assert_eq!(check_qualified_call(&s1, &s_drift), Err(AbiError::SignatureDrift(String::from("add"))));
        let ce = CacheEntry {
            unit_name: String::from("app"),
            src_digest: String::from("aaa"),
            dep_digests: vec![(String::from("math"), String::from("111"))],
            sig: s1,
        };
        assert_eq!(check_cache_valid(&ce, "aaa", &[(String::from("math"), String::from("222"))]), Err(AbiError::CacheStale(String::from("app"))));

        // M10 Memory stale pointer & bounds
        let objs = [
            MemObj { id: 1, size: 16, align: 8, alive: true, mutable: true, initialized: true, active_mut_borrow: false },
            MemObj { id: 2, size: 16, align: 8, alive: false, mutable: true, initialized: true, active_mut_borrow: false },
        ];
        assert_eq!(check_read(&objs, Ptr { prov: 1, offset: 0 }, 8, 8), Ok(()));
        assert_eq!(check_read(&objs, Ptr { prov: 2, offset: 0 }, 4, 4), Err(MemError::StalePointer(2)));

        // M11 Static privilege gate
        assert_eq!(validate_op("cli", Effect::PrivHw, true, true, &[Effect::PrivHw], PrivilegeLevel::Ring3User), Err(UnsafeError::PrivilegeDenied("cli")));
        assert_eq!(validate_op("cli", Effect::PrivHw, true, true, &[Effect::PrivHw], PrivilegeLevel::Ring0Kernel), Ok(()));

        // M12 Trap-preserving constant fold + copy propagation
        let ov = Expr::CheckedAddU8 {
            a: Box::new(Expr::Copy(Box::new(Expr::ConstU8(200)))),
            b: Box::new(Expr::ConstU8(100)),
            exact: false,
        };
        assert_eq!(eval(&fold_const(prop_copy(ov.clone()))), OptResult::TrapOverflow);

        // M13 Extension matrix & deferrals
        assert!(require_authorized(ExtRow::FpF64CanonicalNan));
        assert!(require_authorized(ExtRow::SimdSse2Lane128));
        assert!(require_authorized(ExtRow::AtomicAcqRel));
        assert!(!require_authorized(ExtRow::Avx512));
        assert!(!require_authorized(ExtRow::Aarch64Target));
        assert!(!require_authorized(ExtRow::Riscv64Target));
        assert!(!require_authorized(ExtRow::RelaxedWeakMemory));
        assert!(check_simd_lane(4, 3) && !check_simd_lane(4, 4));
        assert!(check_atomic_load_order(MemOrder::Acquire) && !check_atomic_load_order(MemOrder::Release));

        println!("POLICIES_OK abi=OK memory=OK unsafe=OK opt=OK ext=OK");
        return ExitCode::SUCCESS;
    }
    if args.len() < 3 {
        usage();
        return ExitCode::from(2);
    }
    let cmd = args[1].as_str();
    let path = &args[2];
    if cmd == "explain" {
        return match diag::explain(path) {
            Some(text) => {
                print!("{}", text);
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("PROJECT_ERR CLI: unknown diagnostic code '{}'", path);
                ExitCode::from(1)
            }
        };
    }
    if cmd == "fmt" && args.windows(2).any(|w| w[0] == "--profile" && w[1] == "0.6") {
        return run_fmt_v06(&args[2..]);
    }
    if cmd == "emit-obj" {
        use laras_encode::elf::{emit_elf64_rel, validate_elf64_rel};
        use laras_encode::x64::{decode_seq, encode_seq, X64Instr};
        let seq = [
            X64Instr::Add8RR { dst: 0, src: 1 },
            X64Instr::JcRel8(1),
            X64Instr::Ret,
            X64Instr::Ud2,
            X64Instr::Mov64Imm32 { dst: 0, imm: 42 },
            X64Instr::Add64RR { dst: 15, src: 8 },
            X64Instr::Ret,
        ];
        let text = match encode_seq(&seq) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("ENCODE_ERR {:?}", e);
                return ExitCode::from(1);
            }
        };
        if decode_seq(&text).as_deref() != Some(&seq[..]) {
            eprintln!("ENCODE_ROUNDTRIP_FAIL");
            return ExitCode::from(1);
        }
        let obj = emit_elf64_rel(&text, "checked_add_u8");
        if let Err(e) = validate_elf64_rel(&obj) {
            eprintln!("ELF_VALIDATE_FAIL {:?}", e);
            return ExitCode::from(1);
        }
        if let Err(e) = fs::write(path, &obj) {
            eprintln!("WRITE_ERR {e}");
            return ExitCode::from(2);
        }
        println!("OBJ_OK bytes={} text={} path={}", obj.len(), text.len(), path);
        return ExitCode::SUCCESS;
    }
    if cmd == "verify-exec" {
        use laras_encode::x64::{encode_seq, X64Instr};
        use laras_link::validate_elf64_exec;
        let seq = [
            X64Instr::Add8RR { dst: 0, src: 1 },
            X64Instr::JcRel8(1),
            X64Instr::Ret,
            X64Instr::Ud2,
            X64Instr::Mov64Imm32 { dst: 0, imm: 42 },
            X64Instr::Add64RR { dst: 15, src: 8 },
            X64Instr::Ret,
        ];
        let expected = match encode_seq(&seq) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("ENCODE_ERR {:?}", e);
                return ExitCode::from(1);
            }
        };
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("READ_ERR {e}");
                return ExitCode::from(2);
            }
        };
        match validate_elf64_exec(&bytes, &expected) {
            Ok(entry) => {
                println!(
                    "EXEC_OK entry=0x{:x} bytes={} text={}",
                    entry,
                    bytes.len(),
                    expected.len()
                );
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                println!("REJECT {:?}", e);
                return ExitCode::from(1);
            }
        }
    }
    if cmd == "emit-runnable" && args.len() >= 5 {
        eprintln!("[LEGACY RESEARCH FIXTURE] emit-runnable uses a fixed M08 checked-add template; use 'laras build' for real compilation");
        use laras_encode::elf::{emit_elf64_rel, validate_elf64_rel};
        use laras_encode::x64::{decode_seq, encode_seq, X64Instr};
        let a: u8 = match args[3].parse() {
            Ok(v) => v,
            Err(_) => { eprintln!("BAD_ARG a"); return ExitCode::from(2); }
        };
        let b: u8 = match args[4].parse() {
            Ok(v) => v,
            Err(_) => { eprintln!("BAD_ARG b"); return ExitCode::from(2); }
        };
        let seq = [
            X64Instr::MovAlImm8(a),
            X64Instr::MovClImm8(b),
            X64Instr::Add8RR { dst: 0, src: 1 },
            X64Instr::JcRel8(12), // skip movzx(3) + mov(7) + syscall(2) -> ud2
            X64Instr::MovzxEdiAl,
            X64Instr::Mov64Imm32 { dst: 0, imm: 60 }, // sys_exit
            X64Instr::Syscall,
            X64Instr::Ud2,
        ];
        let text = match encode_seq(&seq) {
            Ok(b) => b,
            Err(e) => { eprintln!("ENCODE_ERR {:?}", e); return ExitCode::from(1); }
        };
        if decode_seq(&text).as_deref() != Some(&seq[..]) {
            eprintln!("ENCODE_ROUNDTRIP_FAIL");
            return ExitCode::from(1);
        }
        let obj = emit_elf64_rel(&text, "_start");
        if let Err(e) = validate_elf64_rel(&obj) {
            eprintln!("ELF_VALIDATE_FAIL {:?}", e);
            return ExitCode::from(1);
        }
        if let Err(e) = fs::write(path, &obj) {
            eprintln!("WRITE_ERR {e}");
            return ExitCode::from(2);
        }
        println!("RUNNABLE_OBJ_OK a={} b={} bytes={} text={}", a, b, obj.len(), text.len());
        return ExitCode::SUCCESS;
    }
    if cmd == "verify-runnable" && args.len() >= 5 {
        eprintln!("[LEGACY RESEARCH FIXTURE] verify-runnable checks a fixed M08 checked-add template; use 'laras build' for real compilation");
        use laras_encode::x64::{encode_seq, X64Instr};
        use laras_link::validate_elf64_exec;
        let a: u8 = match args[3].parse() {
            Ok(v) => v,
            Err(_) => { eprintln!("BAD_ARG a"); return ExitCode::from(2); }
        };
        let b: u8 = match args[4].parse() {
            Ok(v) => v,
            Err(_) => { eprintln!("BAD_ARG b"); return ExitCode::from(2); }
        };
        let seq = [
            X64Instr::MovAlImm8(a),
            X64Instr::MovClImm8(b),
            X64Instr::Add8RR { dst: 0, src: 1 },
            X64Instr::JcRel8(12),
            X64Instr::MovzxEdiAl,
            X64Instr::Mov64Imm32 { dst: 0, imm: 60 },
            X64Instr::Syscall,
            X64Instr::Ud2,
        ];
        let expected = match encode_seq(&seq) {
            Ok(b) => b,
            Err(e) => { eprintln!("ENCODE_ERR {:?}", e); return ExitCode::from(1); }
        };
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(e) => { eprintln!("READ_ERR {e}"); return ExitCode::from(2); }
        };
        match validate_elf64_exec(&bytes, &expected) {
            Ok(entry) => {
                println!("RUNNABLE_EXEC_OK entry=0x{:x} a={} b={} text={}", entry, a, b, expected.len());
                return ExitCode::SUCCESS;
            }
            Err(e) => {
                println!("REJECT {:?}", e);
                return ExitCode::from(1);
            }
        }
    }
    let src = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error reading {}: {}", path, e);
            return ExitCode::from(2);
        }
    };
    let module = match parse_source(&src) {
        Ok(m) => m,
        Err(d) => {
            println!("{}", d);
            return ExitCode::from(1);
        }
    };
    match cmd {
        "report" => {
            let fmt1 = format_module(&module);
            let idemp = match parse_source(&fmt1) {
                Ok(m2) => format_module(&m2) == fmt1,
                Err(_) => false,
            };
            let tm = match check_module(&module) {
                Ok(t) => t,
                Err(e) => {
                    println!("REPORT semantic=ERR {}", e.kind.as_str());
                    return ExitCode::from(1);
                }
            };
            let sm = lower_module(&tm);
            if let Err(e) = validate_sir_module(&sm) {
                println!("REPORT sir=ERR {}", e);
                return ExitCode::from(1);
            }
            let mm = match lower_sir_module_to_mir(&sm) {
                Ok(m) => m,
                Err(e) => {
                    println!("REPORT mir_lower=ERR {}", e);
                    return ExitCode::from(1);
                }
            };
            if let Err(e) = validate_mir_module(BASELINE64, &mm) {
                println!("REPORT mir=ERR {}", e);
                return ExitCode::from(1);
            }
            let sir_blocks: usize = sm.fns.iter().map(|f| f.blocks.len()).sum();
            let sir_instrs: usize = sm.fns.iter().flat_map(|f| &f.blocks).map(|b| b.instrs.len()).sum();
            let mir_blocks: usize = mm.fns.iter().map(|f| f.blocks.len()).sum();
            let mir_instrs: usize = mm.fns.iter().flat_map(|f| &f.blocks).map(|b| b.instrs.len()).sum();
            let cfg = laras_regalloc::linear::AllocConfig::default();
            let mut total_spills = 0usize;
            let mut total_spill_traffic = 0usize;
            let mut total_abi_traffic = 0usize;
            let mut max_frame = 0usize;
            for f in &mm.fns {
                match laras_regalloc::linear::alloc_fn(&cfg, f) {
                    Ok(res) => {
                        if let Err(e) = laras_regalloc::linear::validate_alloc(&cfg, f, &res) {
                            println!("REPORT regalloc=ERR {}", e.to_str_repr());
                            return ExitCode::from(1);
                        }
                        total_spills += res.spill_slots;
                        total_spill_traffic += res.spill_traffic;
                        total_abi_traffic += res.abi_traffic;
                        if res.frame_size > max_frame {
                            max_frame = res.frame_size;
                        }
                    }
                    Err(e) => {
                        println!("REPORT regalloc=ERR {}", e.to_str_repr());
                        return ExitCode::from(1);
                    }
                }
            }
            let opt_theorem_status = driver::check_opt_proof_status();
            println!(
                "REPORT_OK format_idempotent={} fns={} sir_blocks={} sir_instrs={} mir_blocks={} mir_instrs={} spills={} frame={} spill_traffic={} abi_traffic={} opt_fold={} opt_copy={} opt_pass_applied=false",
                idemp,
                mm.fns.len(),
                sir_blocks,
                sir_instrs,
                mir_blocks,
                mir_instrs,
                total_spills,
                max_frame,
                total_spill_traffic,
                total_abi_traffic,
                opt_theorem_status,
                opt_theorem_status
            );
            if opt_theorem_status != "theorem_available" {
                return ExitCode::from(4);
            }
            ExitCode::SUCCESS
        }
        "check-syntax" => {
            let fmt1 = format_module(&module);
            let m2 = match parse_source(&fmt1) {
                Ok(m) => m,
                Err(d) => {
                    println!("REJECT ROUNDTRIP: {}", d);
                    return ExitCode::from(1);
                }
            };
            if m2 != module {
                println!("REJECT ROUNDTRIP: re-parsed AST differs from original");
                return ExitCode::from(1);
            }
            let fmt2 = format_module(&m2);
            if fmt2 != fmt1 {
                println!("REJECT IDEMPOTENCE: fmt(parse(fmt(m))) != fmt(m)");
                return ExitCode::from(1);
            }
            println!("{}", module_fingerprint(&module));
            ExitCode::SUCCESS
        }
        "ast" => {
            println!("{}", module_fingerprint(&module));
            ExitCode::SUCCESS
        }
        "fmt" => {
            let check_only = args.get(3).map(|s| s.as_str()) == Some("--check");
            let formatted = format_module(&module);
            if check_only {
                if formatted == src {
                    ExitCode::SUCCESS
                } else {
                    println!("DIFF {}", path);
                    ExitCode::from(1)
                }
            } else {
                print!("{}", formatted);
                ExitCode::SUCCESS
            }
        }
        "check" => match check_module(&module) {
            Ok(_) => {
                println!("OK");
                ExitCode::SUCCESS
            }
            Err(e) => {
                println!("{}", e);
                ExitCode::from(1)
            }
        },
        "vcgen" => match check_module(&module) {
            Ok(tm) => {
                let rep = laras_semantic::generate_and_check_vcs(&tm);
                for ob in &rep.obligations {
                    println!(
                        "VC|{}|{}|{}|{}|{}|{}|{}",
                        ob.id,
                        ob.fn_name,
                        ob.path_sig,
                        ob.kind.as_str(),
                        ob.status.as_str(),
                        ob.formula,
                        ob.reason
                    );
                }
                println!(
                    "VCGEN_SUMMARY discharged={} refuted={} unsupported={} total={}",
                    rep.discharged,
                    rep.refuted,
                    rep.unsupported,
                    rep.obligations.len()
                );
                if rep.refuted == 0 && rep.unsupported == 0 {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(1)
                }
            }
            Err(e) => {
                println!("{}", e);
                ExitCode::from(1)
            }
        },
        "emit-sir" => {
            let tm = match check_module(&module) {
                Ok(m) => m,
                Err(e) => {
                    println!("{}", e);
                    return ExitCode::from(1);
                }
            };
            let sm = lower_module(&tm);
            if let Err(e) = validate_sir_module(&sm) {
                println!("REJECT SIR {}", e);
                return ExitCode::from(1);
            }
            print!("{}", format_sir_module(&sm));
            ExitCode::SUCCESS
        }
        "emit-mir" => {
            let tm = match check_module(&module) {
                Ok(m) => m,
                Err(e) => {
                    println!("{}", e);
                    return ExitCode::from(1);
                }
            };
            let sm = lower_module(&tm);
            if let Err(e) = validate_sir_module(&sm) {
                println!("REJECT SIR {}", e);
                return ExitCode::from(1);
            }
            let mm = match lower_sir_module_to_mir(&sm) {
                Ok(m) => m,
                Err(e) => {
                    println!("REJECT MIR_LOWER: {}", e);
                    return ExitCode::from(1);
                }
            };
            if let Err(e) = validate_mir_module(BASELINE64, &mm) {
                println!("REJECT MIR {}", e);
                return ExitCode::from(1);
            }
            print!("{}", format_mir_module(&mm));
            ExitCode::SUCCESS
        }
        "eval" | "eval-sir" | "eval-mir" => {
            if args.len() < 4 {
                usage();
                return ExitCode::from(2);
            }
            let fn_name = args[3].as_str();
            let tm = match check_module(&module) {
                Ok(m) => m,
                Err(e) => {
                    println!("{}", e);
                    return ExitCode::from(1);
                }
            };
            let Some(fn_decl) = tm.fns.iter().find(|f| f.name == fn_name) else {
                println!("ERROR unknown function '{}'", fn_name);
                return ExitCode::from(2);
            };
            let raw_args: Vec<&str> = match args.get(4).map(|s| s.as_str()) {
                None | Some("-") => Vec::new(),
                Some(csv) if args.len() == 5 => csv.split(',').collect(),
                Some(_) => args[4..].iter().map(|s| s.as_str()).collect(),
            };
            if raw_args.len() != fn_decl.params.len() {
                println!("ERROR arity mismatch");
                return ExitCode::from(2);
            }
            let mut parsed = Vec::with_capacity(raw_args.len());
            for ((_, ty), s) in fn_decl.params.iter().zip(raw_args.into_iter()) {
                match parse_arg_val(*ty, s) {
                    Some(v) => parsed.push(v),
                    None => {
                        println!("ERROR invalid arg '{}' for type {}", s, ty.as_str());
                        return ExitCode::from(2);
                    }
                }
            }
            if cmd == "eval" {
                let res = eval_fn(&tm, fn_name, &parsed, 2000);
                println!("{}", res.to_out_str());
                ExitCode::SUCCESS
            } else {
                let sm = lower_module(&tm);
                if let Err(e) = validate_sir_module(&sm) {
                    println!("REJECT SIR {}", e);
                    return ExitCode::from(1);
                }
                if cmd == "eval-sir" {
                    let res = eval_sir_fn(&sm, fn_name, &parsed, 4000);
                    println!("{}", res.to_out_str());
                    ExitCode::SUCCESS
                } else {
                    let mm = match lower_sir_module_to_mir(&sm) {
                        Ok(m) => m,
                        Err(e) => {
                            println!("REJECT MIR_LOWER: {}", e);
                            return ExitCode::from(1);
                        }
                    };
                    if let Err(e) = validate_mir_module(BASELINE64, &mm) {
                        println!("REJECT MIR {}", e);
                        return ExitCode::from(1);
                    }
                    let int_args: Vec<i128> = parsed
                        .iter()
                        .map(|v| match v {
                            Val::Int(_, n) => *n,
                            Val::Bool(b) => {
                                if *b {
                                    1
                                } else {
                                    0
                                }
                            }
                            Val::Void => 0,
                        })
                        .collect();
                    let res = eval_mir_fn(&mm, fn_name, &int_args, 4000);
                    println!("{}", res.to_out_str());
                    ExitCode::SUCCESS
                }
            }
        }
        "alloc-mir" if args.len() >= 3 => {
            let src = match fs::read_to_string(&args[2]) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("ERROR {e}");
                    return ExitCode::from(2);
                }
            };
            let rest = &args[3..];
            let allow_spill = !rest.iter().any(|a| a == "--no-spill");
            let mut pool_n = 7usize;
            let mut i = 0usize;
            while i + 1 < rest.len() {
                if rest[i] == "--pool" {
                    if let Ok(n) = rest[i + 1].parse::<usize>() {
                        pool_n = n;
                    }
                    i += 2;
                } else {
                    i += 1;
                }
            }
            let m = match parse_source(&src) {
                Ok(m) => m,
                Err(_) => {
                    println!("REJECT PARSE");
                    return ExitCode::from(1);
                }
            };
            let tm = match check_module(&m) {
                Ok(tm) => tm,
                Err(e) => {
                    println!("REJECT {}", e.kind.as_str());
                    return ExitCode::from(1);
                }
            };
            let sm = lower_module(&tm);
            if let Err(e) = validate_sir_module(&sm) {
                println!("REJECT SIR {}", e);
                return ExitCode::from(1);
            }
            let mm = match lower_sir_module_to_mir(&sm) {
                Ok(m) => m,
                Err(e) => {
                    println!("REJECT MIR_LOWER: {}", e);
                    return ExitCode::from(1);
                }
            };
            if let Err(e) = validate_mir_module(BASELINE64, &mm) {
                println!("REJECT MIR {}", e);
                return ExitCode::from(1);
            }
            let cfg = laras_regalloc::linear::AllocConfig {
                pool: laras_regalloc::linear::pool_of_count(pool_n),
                allow_spill,
                require_fixed_abi: true,
            };
            let mut ok = true;
            for f in &mm.fns {
                match laras_regalloc::linear::alloc_fn(&cfg, f) {
                    Err(e) => {
                        println!("REJECT {}", e.to_str_repr());
                        ok = false;
                    }
                    Ok(res) => match laras_regalloc::linear::validate_alloc(&cfg, f, &res) {
                        Err(e) => {
                            println!("REJECT {}", e.to_str_repr());
                            ok = false;
                        }
                        Ok(_validated) => {
                            println!("{}: {}", f.name, res.to_str_repr());
                        }
                    },
                }
            }
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}

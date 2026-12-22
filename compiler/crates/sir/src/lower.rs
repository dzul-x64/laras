use alloc::vec::Vec;

use laras_frontend::{AssignOp, BinOp, ScalarType, UnOp};
use laras_semantic::check::{BindingId, TypedExpr, TypedFn, TypedModule, TypedStmt};
use laras_semantic::TrapReason;

use crate::ir::{BlockId, OriginId, SirBlock, SirFn, SirInstr, SirModule, SirTerm, SlotId};

struct LowerState {
    next_bb: BlockId,
    next_slot: SlotId,
    next_orig: OriginId,
    slot_types: Vec<(SlotId, ScalarType)>,
    blocks: Vec<SirBlock>,
    cur_bb: BlockId,
    cur_instrs: Vec<SirInstr>,
    terminated: bool,
    label_bbs: Vec<(alloc::string::String, BlockId)>,
    loop_targets: Vec<(BlockId, BlockId)>,
}

impl LowerState {
    fn fresh_slot(&mut self, ty: ScalarType) -> SlotId {
        let id = self.next_slot;
        self.next_slot += 1;
        self.slot_types.push((id, ty));
        id
    }

    fn fresh_bb(&mut self) -> BlockId {
        let id = self.next_bb;
        self.next_bb += 1;
        id
    }

    fn fresh_orig(&mut self) -> OriginId {
        let id = self.next_orig;
        self.next_orig += 1;
        id
    }

    fn emit(&mut self, instr: SirInstr) {
        if !self.terminated {
            self.cur_instrs.push(instr);
        }
    }

    fn seal(&mut self, term: SirTerm) {
        if !self.terminated {
            let instrs = core::mem::take(&mut self.cur_instrs);
            self.blocks.push(SirBlock {
                id: self.cur_bb,
                instrs,
                term,
            });
            self.terminated = true;
        }
    }

    fn switch_to(&mut self, bb: BlockId) {
        self.cur_bb = bb;
        self.cur_instrs.clear();
        self.terminated = false;
    }

    fn add_trap_block(&mut self, reason: TrapReason, orig: OriginId) -> BlockId {
        let tb = self.fresh_bb();
        self.blocks.push(SirBlock {
            id: tb,
            instrs: Vec::new(),
            term: SirTerm::Trap { reason, orig },
        });
        tb
    }

    fn lookup_label_bb(&self, name: &str) -> Option<BlockId> {
        self.label_bbs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, bb)| *bb)
    }

    fn emit_widen_if_needed(
        &mut self,
        src: SlotId,
        src_ty: ScalarType,
        dst_ty: ScalarType,
        orig: OriginId,
    ) -> SlotId {
        if src_ty == dst_ty {
            src
        } else {
            let dst = self.fresh_slot(dst_ty);
            self.emit(SirInstr::Copy { dst, src, orig });
            dst
        }
    }
}

fn is_trapping_bin(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Add
            | BinOp::Sub
            | BinOp::Mul
            | BinOp::Div
            | BinOp::Rem
            | BinOp::Shl
            | BinOp::Shr
    )
}

fn default_trap_for_op(op: BinOp) -> TrapReason {
    match op {
        BinOp::Div | BinOp::Rem => TrapReason::DivByZero,
        BinOp::Shl | BinOp::Shr => TrapReason::ShiftOutOfRange,
        _ => TrapReason::Overflow,
    }
}

fn lower_expr(st: &mut LowerState, expr: &TypedExpr) -> SlotId {
    match expr {
        TypedExpr::IntLit(ty, val) => {
            let dst = st.fresh_slot(*ty);
            let orig = st.fresh_orig();
            st.emit(SirInstr::ConstInt {
                dst,
                ty: *ty,
                val: *val,
                orig,
            });
            dst
        }
        TypedExpr::BoolLit(val) => {
            let dst = st.fresh_slot(ScalarType::Bool);
            let orig = st.fresh_orig();
            st.emit(SirInstr::ConstBool {
                dst,
                val: *val,
                orig,
            });
            dst
        }
        TypedExpr::Var(id, _) => *id,
        TypedExpr::UnOp(UnOp::Neg, arg, ty) => {
            let src = lower_expr(st, arg);
            let dst = st.fresh_slot(*ty);
            let orig = st.fresh_orig();
            let trap_bb = st.add_trap_block(TrapReason::Overflow, orig);
            let ok_next = st.fresh_bb();
            st.seal(SirTerm::CheckedNeg {
                dst,
                src,
                ty: *ty,
                ok_next,
                trap_bb,
                orig,
            });
            st.switch_to(ok_next);
            dst
        }
        TypedExpr::UnOp(UnOp::BitNot, arg, ty) => {
            let src = lower_expr(st, arg);
            let dst = st.fresh_slot(*ty);
            let orig = st.fresh_orig();
            st.emit(SirInstr::BitNot {
                dst,
                src,
                ty: *ty,
                orig,
            });
            dst
        }
        TypedExpr::UnOp(UnOp::LogNot, arg, _) => {
            let src = lower_expr(st, arg);
            let dst = st.fresh_slot(ScalarType::Bool);
            let orig = st.fresh_orig();
            st.emit(SirInstr::LogNot { dst, src, orig });
            dst
        }
        TypedExpr::BinOp(BinOp::And, lhs, rhs, _, _) => {
            let res = st.fresh_slot(ScalarType::Bool);
            let l_slot = lower_expr(st, lhs);
            let orig = st.fresh_orig();
            let rhs_bb = st.fresh_bb();
            let false_bb = st.fresh_bb();
            let join_bb = st.fresh_bb();
            st.seal(SirTerm::Branch {
                cond: l_slot,
                then_bb: rhs_bb,
                else_bb: false_bb,
                orig,
            });
            st.switch_to(false_bb);
            st.emit(SirInstr::ConstBool {
                dst: res,
                val: false,
                orig,
            });
            st.seal(SirTerm::Goto {
                target: join_bb,
                orig,
            });
            st.switch_to(rhs_bb);
            let r_slot = lower_expr(st, rhs);
            st.emit(SirInstr::Copy {
                dst: res,
                src: r_slot,
                orig,
            });
            st.seal(SirTerm::Goto {
                target: join_bb,
                orig,
            });
            st.switch_to(join_bb);
            res
        }
        TypedExpr::BinOp(BinOp::Or, lhs, rhs, _, _) => {
            let res = st.fresh_slot(ScalarType::Bool);
            let l_slot = lower_expr(st, lhs);
            let orig = st.fresh_orig();
            let rhs_bb = st.fresh_bb();
            let true_bb = st.fresh_bb();
            let join_bb = st.fresh_bb();
            st.seal(SirTerm::Branch {
                cond: l_slot,
                then_bb: true_bb,
                else_bb: rhs_bb,
                orig,
            });
            st.switch_to(true_bb);
            st.emit(SirInstr::ConstBool {
                dst: res,
                val: true,
                orig,
            });
            st.seal(SirTerm::Goto {
                target: join_bb,
                orig,
            });
            st.switch_to(rhs_bb);
            let r_slot = lower_expr(st, rhs);
            st.emit(SirInstr::Copy {
                dst: res,
                src: r_slot,
                orig,
            });
            st.seal(SirTerm::Goto {
                target: join_bb,
                orig,
            });
            st.switch_to(join_bb);
            res
        }
        TypedExpr::BinOp(op, lhs, rhs, op_ty, res_ty) => {
            // Strict left-to-right operand evaluation.
            let l_raw = lower_expr(st, lhs);
            let orig = st.fresh_orig();
            let l_slot = st.emit_widen_if_needed(l_raw, lhs.ty(), *op_ty, orig);
            let r_raw = lower_expr(st, rhs);
            let r_slot = if matches!(op, BinOp::Shl | BinOp::Shr) {
                r_raw
            } else {
                st.emit_widen_if_needed(r_raw, rhs.ty(), *op_ty, orig)
            };
            let dst = st.fresh_slot(*res_ty);
            if is_trapping_bin(*op) {
                let trap_bb = st.add_trap_block(default_trap_for_op(*op), orig);
                let ok_next = st.fresh_bb();
                st.seal(SirTerm::CheckedBin {
                    dst,
                    op: *op,
                    lhs: l_slot,
                    rhs: r_slot,
                    op_ty: *op_ty,
                    ok_next,
                    trap_bb,
                    orig,
                });
                st.switch_to(ok_next);
            } else {
                st.emit(SirInstr::PureBin {
                    dst,
                    op: *op,
                    lhs: l_slot,
                    rhs: r_slot,
                    op_ty: *op_ty,
                    orig,
                });
            }
            dst
        }
        TypedExpr::Cast(arg, dst_ty) => {
            let src = lower_expr(st, arg);
            let dst = st.fresh_slot(*dst_ty);
            let orig = st.fresh_orig();
            let trap_bb = st.add_trap_block(TrapReason::ConvOverflow, orig);
            let ok_next = st.fresh_bb();
            st.seal(SirTerm::CheckedCast {
                dst,
                src,
                dst_ty: *dst_ty,
                ok_next,
                trap_bb,
                orig,
            });
            st.switch_to(ok_next);
            dst
        }
        TypedExpr::WrapCall(op_name, lhs, rhs, ty) => {
            let l_raw = lower_expr(st, lhs);
            let orig = st.fresh_orig();
            let l_slot = st.emit_widen_if_needed(l_raw, lhs.ty(), *ty, orig);
            let r_raw = lower_expr(st, rhs);
            let r_slot = st.emit_widen_if_needed(r_raw, rhs.ty(), *ty, orig);
            let dst = st.fresh_slot(*ty);
            st.emit(SirInstr::WrapBin {
                dst,
                op_name: op_name.clone(),
                lhs: l_slot,
                rhs: r_slot,
                ty: *ty,
                orig,
            });
            dst
        }
        TypedExpr::Call(callee, args, ret_ty) => {
            let mut arg_slots = Vec::with_capacity(args.len());
            for a in args {
                arg_slots.push(lower_expr(st, a));
            }
            let orig = st.fresh_orig();
            let dst = st.fresh_slot(*ret_ty);
            if *ret_ty == ScalarType::Void {
                st.emit(SirInstr::Call {
                    dst: None,
                    callee: callee.clone(),
                    args: arg_slots,
                    orig,
                });
            } else {
                st.emit(SirInstr::Call {
                    dst: Some(dst),
                    callee: callee.clone(),
                    args: arg_slots,
                    orig,
                });
            }
            dst
        }
    }
}

fn lower_stmt(st: &mut LowerState, stmt: &TypedStmt) {
    match stmt {
        TypedStmt::Decl { init: None, .. } => {}
        TypedStmt::Decl {
            id,
            init: Some(init),
            ..
        } => {
            if st.terminated {
                return;
            }
            let src = lower_expr(st, init);
            let orig = st.fresh_orig();
            st.emit(SirInstr::Copy {
                dst: *id,
                src,
                orig,
            });
        }
        TypedStmt::Assign {
            id,
            op: AssignOp::Assign,
            val,
            ..
        } => {
            if st.terminated {
                return;
            }
            let src = lower_expr(st, val);
            let orig = st.fresh_orig();
            st.emit(SirInstr::Copy {
                dst: *id,
                src,
                orig,
            });
        }
        TypedStmt::Assign { id, op, val, ty } => {
            if st.terminated {
                return;
            }
            let r_slot = lower_expr(st, val);
            let orig = st.fresh_orig();
            let bop = match op {
                AssignOp::AddAssign => BinOp::Add,
                AssignOp::SubAssign => BinOp::Sub,
                AssignOp::MulAssign => BinOp::Mul,
                AssignOp::DivAssign => BinOp::Div,
                AssignOp::RemAssign => BinOp::Rem,
                AssignOp::BitAndAssign => BinOp::BitAnd,
                AssignOp::BitOrAssign => BinOp::BitOr,
                AssignOp::BitXorAssign => BinOp::BitXor,
                AssignOp::ShlAssign => BinOp::Shl,
                AssignOp::ShrAssign => BinOp::Shr,
                AssignOp::Assign => BinOp::Add,
            };
            let tmp = st.fresh_slot(*ty);
            if is_trapping_bin(bop) {
                let trap_bb = st.add_trap_block(default_trap_for_op(bop), orig);
                let ok_next = st.fresh_bb();
                st.seal(SirTerm::CheckedBin {
                    dst: tmp,
                    op: bop,
                    lhs: *id,
                    rhs: r_slot,
                    op_ty: *ty,
                    ok_next,
                    trap_bb,
                    orig,
                });
                st.switch_to(ok_next);
            } else {
                st.emit(SirInstr::PureBin {
                    dst: tmp,
                    op: bop,
                    lhs: *id,
                    rhs: r_slot,
                    op_ty: *ty,
                    orig,
                });
            }
            st.emit(SirInstr::Copy {
                dst: *id,
                src: tmp,
                orig,
            });
        }
        TypedStmt::If {
            branches,
            else_body,
        } => {
            if st.terminated {
                return;
            }
            let join_bb = st.fresh_bb();
            for (c, b) in branches {
                let c_slot = lower_expr(st, c);
                let orig = st.fresh_orig();
                let then_bb = st.fresh_bb();
                let else_bb = st.fresh_bb();
                st.seal(SirTerm::Branch {
                    cond: c_slot,
                    then_bb,
                    else_bb,
                    orig,
                });
                st.switch_to(then_bb);
                lower_stmts(st, b);
                if !st.terminated {
                    let o = st.fresh_orig();
                    st.seal(SirTerm::Goto {
                        target: join_bb,
                        orig: o,
                    });
                }
                st.switch_to(else_bb);
            }
            if let Some(eb) = else_body {
                lower_stmts(st, eb);
            }
            if !st.terminated {
                let o = st.fresh_orig();
                st.seal(SirTerm::Goto {
                    target: join_bb,
                    orig: o,
                });
            }
            st.switch_to(join_bb);
        }
        TypedStmt::While { cond, body } => {
            if st.terminated {
                return;
            }
            let cond_bb = st.fresh_bb();
            let body_bb = st.fresh_bb();
            let exit_bb = st.fresh_bb();
            let orig = st.fresh_orig();
            st.seal(SirTerm::Goto {
                target: cond_bb,
                orig,
            });
            st.switch_to(cond_bb);
            let c_slot = lower_expr(st, cond);
            st.seal(SirTerm::Branch {
                cond: c_slot,
                then_bb: body_bb,
                else_bb: exit_bb,
                orig,
            });
            st.loop_targets.push((cond_bb, exit_bb));
            st.switch_to(body_bb);
            lower_stmts(st, body);
            if !st.terminated {
                st.seal(SirTerm::Goto {
                    target: cond_bb,
                    orig,
                });
            }
            st.loop_targets.pop();
            st.switch_to(exit_bb);
        }
        TypedStmt::Break => {
            if st.terminated {
                return;
            }
            if let Some(&(_, exit_bb)) = st.loop_targets.last() {
                let orig = st.fresh_orig();
                st.seal(SirTerm::Goto {
                    target: exit_bb,
                    orig,
                });
            }
        }
        TypedStmt::Continue => {
            if st.terminated {
                return;
            }
            if let Some(&(cond_bb, _)) = st.loop_targets.last() {
                let orig = st.fresh_orig();
                st.seal(SirTerm::Goto {
                    target: cond_bb,
                    orig,
                });
            }
        }
        TypedStmt::Return(None) => {
            if st.terminated {
                return;
            }
            let orig = st.fresh_orig();
            st.seal(SirTerm::Ret { val: None, orig });
        }
        TypedStmt::Return(Some(e)) => {
            if st.terminated {
                return;
            }
            let s = lower_expr(st, e);
            let orig = st.fresh_orig();
            st.seal(SirTerm::Ret { val: Some(s), orig });
        }
        TypedStmt::Label(name) => {
            if let Some(bb) = st.lookup_label_bb(name) {
                let orig = st.fresh_orig();
                if !st.terminated {
                    st.seal(SirTerm::Goto { target: bb, orig });
                }
                st.switch_to(bb);
            }
        }
        TypedStmt::Jump(target) => {
            if st.terminated {
                return;
            }
            if let Some(bb) = st.lookup_label_bb(target) {
                let orig = st.fresh_orig();
                st.seal(SirTerm::Goto { target: bb, orig });
            }
        }
        TypedStmt::CallStmt { callee, args } => {
            if st.terminated {
                return;
            }
            let mut arg_slots = Vec::with_capacity(args.len());
            for a in args {
                arg_slots.push(lower_expr(st, a));
            }
            let orig = st.fresh_orig();
            st.emit(SirInstr::Call {
                dst: None,
                callee: callee.clone(),
                args: arg_slots,
                orig,
            });
        }
        TypedStmt::Requires(_)
        | TypedStmt::Ensures(_)
        | TypedStmt::Invariant(_)
        | TypedStmt::Decreases(_)
        | TypedStmt::GhostDecl { .. } => {}
    }
}

fn lower_stmts(st: &mut LowerState, stmts: &[TypedStmt]) {
    for s in stmts {
        lower_stmt(st, s);
    }
}

fn collect_decl_slots(
    stmts: &[TypedStmt],
    max_slot: &mut BindingId,
    slot_types: &mut Vec<(SlotId, ScalarType)>,
    labels: &mut Vec<alloc::string::String>,
) {
    for s in stmts {
        match s {
            TypedStmt::Decl { id, ty, .. } => {
                if *id + 1 > *max_slot {
                    *max_slot = *id + 1;
                }
                slot_types.push((*id, *ty));
            }
            TypedStmt::Label(n) => labels.push(n.clone()),
            TypedStmt::If {
                branches,
                else_body,
            } => {
                for (_, b) in branches {
                    collect_decl_slots(b, max_slot, slot_types, labels);
                }
                if let Some(eb) = else_body {
                    collect_decl_slots(eb, max_slot, slot_types, labels);
                }
            }
            TypedStmt::While { body, .. } => {
                collect_decl_slots(body, max_slot, slot_types, labels);
            }
            _ => {}
        }
    }
}

pub fn lower_fn(f: &TypedFn) -> SirFn {
    let mut max_slot = 0usize;
    let mut slot_types = f.params.clone();
    for (id, _) in &f.params {
        if *id + 1 > max_slot {
            max_slot = *id + 1;
        }
    }
    let mut labels = Vec::new();
    collect_decl_slots(&f.body, &mut max_slot, &mut slot_types, &mut labels);
    let mut st = LowerState {
        next_bb: 1,
        next_slot: max_slot,
        next_orig: 1,
        slot_types,
        blocks: Vec::new(),
        cur_bb: 0,
        cur_instrs: Vec::new(),
        terminated: false,
        label_bbs: Vec::new(),
        loop_targets: Vec::new(),
    };
    for name in labels {
        let bb = st.fresh_bb();
        st.label_bbs.push((name, bb));
    }
    lower_stmts(&mut st, &f.body);
    if !st.terminated {
        let orig = st.fresh_orig();
        st.seal(SirTerm::Ret { val: None, orig });
    }
    SirFn {
        name: f.name.clone(),
        params: f.params.clone(),
        ret_ty: f.ret_ty,
        slot_types: st.slot_types,
        stack_objs: Vec::new(),
        entry: 0,
        blocks: st.blocks,
    }
}

pub fn lower_module(m: &TypedModule) -> SirModule {
    let erased = laras_semantic::check::erase_contracts_and_ghost(m);
    let m = &erased;
    let mut fns: Vec<SirFn> = m.fns.iter().map(lower_fn).collect();
    for vf in &m.v3_fns {
        fns.push(crate::v3_lower::lower_v3_fn(vf, &m.structs));
    }
    SirModule { fns }
}

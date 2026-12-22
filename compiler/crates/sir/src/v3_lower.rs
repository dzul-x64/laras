use alloc::string::String;
use alloc::vec::Vec;

use laras_frontend::{AssignOp, BinOp, ScalarType, UnOp};
use laras_semantic::check::BindingId;
use laras_semantic::types::{array_stride, compute_layout, ResolvedType, StructLayout, TrapReason};
use laras_semantic::v3::{V3Expr, V3Fn, V3Stmt};

use crate::ir::{BlockId, OriginId, SirBlock, SirFn, SirInstr, SirTerm, SlotId, StackObjSpec};

#[derive(Clone, Debug)]
enum ValRepr {
    Scalar(SlotId, ScalarType),
    Obj {
        addr: SlotId,
        ty: ResolvedType,
    },
    Ptr {
        addr: SlotId,
        rem: SlotId,
        origin: SlotId,
        elem_ty: ResolvedType,
    },
    Addr {
        raw: SlotId,
        origin: SlotId,
    },
    Slice {
        base: SlotId,
        len: SlotId,
        elem_ty: ResolvedType,
    },
    Void,
}

#[derive(Clone, Debug)]
enum BindingLoc {
    /// Stack-backed scalar or aggregate (addressable or aggregate)
    Stack {
        obj_id: usize,
        origin_id: u64,
        ty: ResolvedType,
    },
    /// By-value struct/array param passed via caller-allocated address
    ParamAddr {
        addr: SlotId,
        origin_id: u64,
        ty: ResolvedType,
    },
    /// Non-address-taken scalar
    Reg { slot: SlotId, ty: ScalarType },
    /// Pointer handle (addr, rem, origin)
    Ptr {
        addr: SlotId,
        rem: SlotId,
        origin: SlotId,
        elem_ty: ResolvedType,
    },
    /// Raw address (raw, origin)
    Addr { raw: SlotId, origin: SlotId },
    /// Slice handle (base, len)
    Slice {
        base: SlotId,
        len: SlotId,
        elem_ty: ResolvedType,
    },
}

#[derive(Clone, Debug)]
struct PlaceAddr {
    addr: SlotId,
    rem: SlotId,
    origin: SlotId,
    ty: ResolvedType,
}

struct LoopTargets {
    break_bb: BlockId,
    cont_bb: BlockId,
}

struct V3Lower<'a> {
    structs: &'a [StructLayout],
    addr_taken: Vec<BindingId>,
    next_slot: SlotId,
    next_bb: BlockId,
    next_orig: OriginId,
    next_obj_id: usize,
    next_origin_num: u64,
    slot_types: Vec<(SlotId, ScalarType)>,
    stack_objs: Vec<StackObjSpec>,
    blocks: Vec<SirBlock>,
    cur_bb: BlockId,
    cur_instrs: Vec<SirInstr>,
    terminated: bool,
    bindings: Vec<(BindingId, BindingLoc)>,
    label_bbs: Vec<(String, BlockId)>,
    loop_targets: Vec<LoopTargets>,
}

impl<'a> V3Lower<'a> {
    fn fresh_slot(&mut self, ty: ScalarType) -> SlotId {
        let s = self.next_slot;
        self.next_slot += 1;
        self.slot_types.push((s, ty));
        s
    }

    fn fresh_bb(&mut self) -> BlockId {
        let b = self.next_bb;
        self.next_bb += 1;
        b
    }

    fn fresh_orig(&mut self) -> OriginId {
        let o = self.next_orig;
        self.next_orig += 1;
        o
    }

    fn alloc_obj(&mut self, ty: &ResolvedType) -> (usize, u64) {
        let l = compute_layout(ty, self.structs).expect("validated layout");
        let id = self.next_obj_id;
        self.next_obj_id += 1;
        let origin_num = self.next_origin_num;
        self.next_origin_num += 1;
        self.stack_objs.push(StackObjSpec {
            id,
            size: l.size.max(1) as u32,
            align: l.align.max(1) as u32,
        });
        (id, origin_num)
    }

    fn emit(&mut self, ins: SirInstr) {
        if !self.terminated {
            self.cur_instrs.push(ins);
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

    fn emit_trap_bb(&mut self, reason: TrapReason, orig: OriginId) -> BlockId {
        let tb = self.fresh_bb();
        self.blocks.push(SirBlock {
            id: tb,
            instrs: Vec::new(),
            term: SirTerm::Trap { reason, orig },
        });
        tb
    }

    fn const_u64(&mut self, val: u64) -> SlotId {
        let s = self.fresh_slot(ScalarType::U64);
        let orig = self.fresh_orig();
        self.emit(SirInstr::ConstInt {
            dst: s,
            ty: ScalarType::U64,
            val: val as i128,
            orig,
        });
        s
    }

    fn to_u64(&mut self, s: SlotId, ty: ScalarType) -> SlotId {
        if ty == ScalarType::U64 {
            return s;
        }
        let dst = self.fresh_slot(ScalarType::U64);
        let ok = self.fresh_bb();
        let orig = self.fresh_orig();
        let trap = self.emit_trap_bb(TrapReason::Bounds, orig);
        self.seal(SirTerm::CheckedCast {
            dst,
            src: s,
            dst_ty: ScalarType::U64,
            ok_next: ok,
            trap_bb: trap,
            orig,
        });
        self.switch_to(ok);
        dst
    }

    fn add_offset(&mut self, base: SlotId, byte_off: SlotId) -> SlotId {
        let dst = self.fresh_slot(ScalarType::U64);
        let orig = self.fresh_orig();
        self.emit(SirInstr::WrapBin {
            dst,
            op_name: String::from("add"),
            lhs: base,
            rhs: byte_off,
            ty: ScalarType::U64,
            orig,
        });
        dst
    }

    fn sub_u64(&mut self, lhs: SlotId, rhs: SlotId) -> SlotId {
        let dst = self.fresh_slot(ScalarType::U64);
        let orig = self.fresh_orig();
        self.emit(SirInstr::WrapBin {
            dst,
            op_name: String::from("sub"),
            lhs,
            rhs,
            ty: ScalarType::U64,
            orig,
        });
        dst
    }

    fn mul_u64(&mut self, lhs: SlotId, rhs: SlotId) -> SlotId {
        let dst = self.fresh_slot(ScalarType::U64);
        let orig = self.fresh_orig();
        self.emit(SirInstr::WrapBin {
            dst,
            op_name: String::from("mul"),
            lhs,
            rhs,
            ty: ScalarType::U64,
            orig,
        });
        dst
    }

    fn copy_value_to_addr(&mut self, dst_addr: SlotId, base_off: u32, ty: &ResolvedType, src: &ValRepr) {
        match (ty, src) {
            (ResolvedType::Scalar(sc), ValRepr::Scalar(s, _)) => {
                let orig = self.fresh_orig();
                self.emit(SirInstr::StoreMem {
                    addr: dst_addr,
                    offset: base_off,
                    src: *s,
                    ty: *sc,
                    orig,
                });
            }
            (ResolvedType::Array(elem, n), ValRepr::Obj { addr: src_addr, .. }) => {
                let stride = array_stride(elem, self.structs).expect("stride") as u32;
                for i in 0..(*n as u32) {
                    let off = base_off + i * stride;
                    self.copy_addr_to_addr(dst_addr, off, *src_addr, i * stride, elem);
                }
            }
            (ResolvedType::Struct(name), ValRepr::Obj { addr: src_addr, .. }) => {
                let sl = self
                    .structs
                    .iter()
                    .find(|s| s.name == *name)
                    .expect("struct")
                    .clone();
                for fl in &sl.fields {
                    self.copy_addr_to_addr(
                        dst_addr,
                        base_off + fl.offset as u32,
                        *src_addr,
                        fl.offset as u32,
                        &fl.ty,
                    );
                }
            }
            _ => {}
        }
    }

    fn copy_addr_to_addr(
        &mut self,
        dst_addr: SlotId,
        dst_off: u32,
        src_addr: SlotId,
        src_off: u32,
        ty: &ResolvedType,
    ) {
        match ty {
            ResolvedType::Scalar(sc) => {
                let tmp = self.fresh_slot(*sc);
                let orig1 = self.fresh_orig();
                self.emit(SirInstr::LoadMem {
                    dst: tmp,
                    addr: src_addr,
                    offset: src_off,
                    ty: *sc,
                    orig: orig1,
                });
                let orig2 = self.fresh_orig();
                self.emit(SirInstr::StoreMem {
                    addr: dst_addr,
                    offset: dst_off,
                    src: tmp,
                    ty: *sc,
                    orig: orig2,
                });
            }
            ResolvedType::Array(elem, n) => {
                let stride = array_stride(elem, self.structs).expect("stride") as u32;
                for i in 0..(*n as u32) {
                    self.copy_addr_to_addr(
                        dst_addr,
                        dst_off + i * stride,
                        src_addr,
                        src_off + i * stride,
                        elem,
                    );
                }
            }
            ResolvedType::Struct(name) => {
                let sl = self
                    .structs
                    .iter()
                    .find(|s| s.name == *name)
                    .expect("struct")
                    .clone();
                for fl in &sl.fields {
                    self.copy_addr_to_addr(
                        dst_addr,
                        dst_off + fl.offset as u32,
                        src_addr,
                        src_off + fl.offset as u32,
                        &fl.ty,
                    );
                }
            }
            _ => {}
        }
    }

    fn lookup(&self, id: BindingId) -> BindingLoc {
        self.bindings
            .iter()
            .find(|(b, _)| *b == id)
            .map(|(_, l)| l.clone())
            .expect("binding exists")
    }

    fn set_binding(&mut self, id: BindingId, loc: BindingLoc) {
        if let Some((_, existing)) = self.bindings.iter_mut().find(|(b, _)| *b == id) {
            *existing = loc;
        } else {
            self.bindings.push((id, loc));
        }
    }

    fn lower_place(&mut self, e: &V3Expr) -> PlaceAddr {
        match e {
            V3Expr::Var(id, ty) => match self.lookup(*id) {
                BindingLoc::Stack {
                    obj_id,
                    origin_id,
                    ..
                } => {
                    let addr = self.fresh_slot(ScalarType::U64);
                    let orig = self.fresh_orig();
                    self.emit(SirInstr::AddrOfLocal {
                        dst: addr,
                        obj_id,
                        orig,
                    });
                    let rem = match ty {
                        ResolvedType::Array(_, n) => self.const_u64(*n),
                        _ => self.const_u64(1),
                    };
                    let origin = self.const_u64(origin_id);
                    PlaceAddr {
                        addr,
                        rem,
                        origin,
                        ty: ty.clone(),
                    }
                }
                BindingLoc::ParamAddr {
                    addr,
                    origin_id,
                    ..
                } => {
                    let rem = match ty {
                        ResolvedType::Array(_, n) => self.const_u64(*n),
                        _ => self.const_u64(1),
                    };
                    let origin = self.const_u64(origin_id);
                    PlaceAddr {
                        addr,
                        rem,
                        origin,
                        ty: ty.clone(),
                    }
                }
                _ => panic!("non-addressable binding in lower_place"),
            },
            V3Expr::Field {
                base, offset, ty, ..
            } => {
                let b = self.lower_place(base);
                let off_s = self.const_u64(*offset);
                let addr = self.add_offset(b.addr, off_s);
                let rem = match ty {
                    ResolvedType::Array(_, n) => self.const_u64(*n),
                    _ => self.const_u64(1),
                };
                PlaceAddr {
                    addr,
                    rem,
                    origin: b.origin,
                    ty: ty.clone(),
                }
            }
            V3Expr::Index { base, idx, ty } => {
                let (baddr, blen, borigin) = match base.ty() {
                    ResolvedType::Slice { .. } => match self.lower_expr(base) {
                        ValRepr::Slice { base: sb, len, .. } => {
                            let z = self.const_u64(0);
                            (sb, len, z)
                        }
                        _ => panic!("expected slice"),
                    },
                    ResolvedType::Array(_, n) => {
                        let p = self.lower_place(base);
                        let len = self.const_u64(n);
                        (p.addr, len, p.origin)
                    }
                    _ => panic!("invalid index base"),
                };
                let (iv, isc) = match self.lower_expr(idx) {
                    ValRepr::Scalar(s, sc) => (s, sc),
                    _ => panic!("index must be scalar"),
                };
                let idx_u64 = self.to_u64(iv, isc);
                let ok = self.fresh_bb();
                let orig = self.fresh_orig();
                let trap = self.emit_trap_bb(TrapReason::Bounds, orig);
                self.seal(SirTerm::CheckedBounds {
                    idx: idx_u64,
                    len: blen,
                    ok_next: ok,
                    trap_bb: trap,
                    orig,
                });
                self.switch_to(ok);
                let stride = array_stride(ty, self.structs).expect("stride");
                let stride_s = self.const_u64(stride);
                let byte_off = self.mul_u64(idx_u64, stride_s);
                let elem_addr = self.add_offset(baddr, byte_off);
                let rem = self.sub_u64(blen, idx_u64);
                PlaceAddr {
                    addr: elem_addr,
                    rem,
                    origin: borigin,
                    ty: ty.clone(),
                }
            }
            _ => panic!("unsupported place expr"),
        }
    }

    fn lower_expr(&mut self, e: &V3Expr) -> ValRepr {
        match e {
            V3Expr::IntLit(ty, val) => {
                let s = self.fresh_slot(*ty);
                let orig = self.fresh_orig();
                self.emit(SirInstr::ConstInt {
                    dst: s,
                    ty: *ty,
                    val: *val,
                    orig,
                });
                ValRepr::Scalar(s, *ty)
            }
            V3Expr::BoolLit(b) => {
                let s = self.fresh_slot(ScalarType::Bool);
                let orig = self.fresh_orig();
                self.emit(SirInstr::ConstBool {
                    dst: s,
                    val: *b,
                    orig,
                });
                ValRepr::Scalar(s, ScalarType::Bool)
            }
            V3Expr::Var(id, ty) => match self.lookup(*id) {
                BindingLoc::Reg { slot, ty: sc } => ValRepr::Scalar(slot, sc),
                BindingLoc::Stack { obj_id, .. } => {
                    let addr = self.fresh_slot(ScalarType::U64);
                    let orig = self.fresh_orig();
                    self.emit(SirInstr::AddrOfLocal {
                        dst: addr,
                        obj_id,
                        orig,
                    });
                    if let ResolvedType::Scalar(sc) = ty {
                        let dst = self.fresh_slot(*sc);
                        let orig2 = self.fresh_orig();
                        self.emit(SirInstr::LoadMem {
                            dst,
                            addr,
                            offset: 0,
                            ty: *sc,
                            orig: orig2,
                        });
                        ValRepr::Scalar(dst, *sc)
                    } else {
                        ValRepr::Obj {
                            addr,
                            ty: ty.clone(),
                        }
                    }
                }
                BindingLoc::ParamAddr { addr, .. } => ValRepr::Obj {
                    addr,
                    ty: ty.clone(),
                },
                BindingLoc::Ptr {
                    addr,
                    rem,
                    origin,
                    elem_ty,
                } => ValRepr::Ptr {
                    addr,
                    rem,
                    origin,
                    elem_ty,
                },
                BindingLoc::Addr { raw, origin } => ValRepr::Addr { raw, origin },
                BindingLoc::Slice { base, len, elem_ty } => {
                    ValRepr::Slice { base, len, elem_ty }
                }
            },
            V3Expr::ArrayLit(elems, ty) => {
                let (obj_id, _) = self.alloc_obj(ty);
                let addr = self.fresh_slot(ScalarType::U64);
                let orig = self.fresh_orig();
                self.emit(SirInstr::AddrOfLocal {
                    dst: addr,
                    obj_id,
                    orig,
                });
                let elem_ty = match ty {
                    ResolvedType::Array(et, _) => et.as_ref().clone(),
                    _ => panic!("array literal type"),
                };
                let stride = array_stride(&elem_ty, self.structs).expect("stride") as u32;
                for (i, el) in elems.iter().enumerate() {
                    let ev = self.lower_expr(el);
                    self.copy_value_to_addr(addr, (i as u32) * stride, &elem_ty, &ev);
                }
                ValRepr::Obj {
                    addr,
                    ty: ty.clone(),
                }
            }
            V3Expr::StructLit { name, fields, ty } => {
                let (obj_id, _) = self.alloc_obj(ty);
                let addr = self.fresh_slot(ScalarType::U64);
                let orig = self.fresh_orig();
                self.emit(SirInstr::AddrOfLocal {
                    dst: addr,
                    obj_id,
                    orig,
                });
                let sl = self
                    .structs
                    .iter()
                    .find(|s| s.name == *name)
                    .expect("struct")
                    .clone();
                for (fname, fexpr) in fields {
                    let fl = sl.fields.iter().find(|f| f.name == *fname).expect("field");
                    let fv = self.lower_expr(fexpr);
                    self.copy_value_to_addr(addr, fl.offset as u32, &fl.ty, &fv);
                }
                ValRepr::Obj {
                    addr,
                    ty: ty.clone(),
                }
            }
            V3Expr::Field { .. } | V3Expr::Index { .. } => {
                let p = self.lower_place(e);
                if let ResolvedType::Scalar(sc) = &p.ty {
                    let dst = self.fresh_slot(*sc);
                    let orig = self.fresh_orig();
                    self.emit(SirInstr::LoadMem {
                        dst,
                        addr: p.addr,
                        offset: 0,
                        ty: *sc,
                        orig,
                    });
                    ValRepr::Scalar(dst, *sc)
                } else {
                    ValRepr::Obj {
                        addr: p.addr,
                        ty: p.ty,
                    }
                }
            }
            V3Expr::AddrOf { place, ty, .. } => {
                let p = self.lower_place(place);
                let elem_ty = match ty {
                    ResolvedType::Ptr { inner, .. } => inner.as_ref().clone(),
                    _ => p.ty.clone(),
                };
                ValRepr::Ptr {
                    addr: p.addr,
                    rem: p.rem,
                    origin: p.origin,
                    elem_ty,
                }
            }
            V3Expr::Load { ptr, ty } => {
                let pv = self.lower_expr(ptr);
                let paddr = match pv {
                    ValRepr::Ptr { addr, .. } => addr,
                    _ => panic!("load expects ptr"),
                };
                if let ResolvedType::Scalar(sc) = ty {
                    let dst = self.fresh_slot(*sc);
                    let orig = self.fresh_orig();
                    self.emit(SirInstr::LoadMem {
                        dst,
                        addr: paddr,
                        offset: 0,
                        ty: *sc,
                        orig,
                    });
                    ValRepr::Scalar(dst, *sc)
                } else {
                    ValRepr::Obj {
                        addr: paddr,
                        ty: ty.clone(),
                    }
                }
            }
            V3Expr::Offset { ptr, delta, .. } => {
                let (paddr, prem, porigin, elem_ty) = match self.lower_expr(ptr) {
                    ValRepr::Ptr {
                        addr,
                        rem,
                        origin,
                        elem_ty,
                    } => (addr, rem, origin, elem_ty),
                    _ => panic!("offset expects ptr"),
                };
                let (dv, dsc) = match self.lower_expr(delta) {
                    ValRepr::Scalar(s, sc) => (s, sc),
                    _ => panic!("offset delta scalar"),
                };
                let d_u64 = self.to_u64(dv, dsc);
                let ok = self.fresh_bb();
                let orig = self.fresh_orig();
                let trap = self.emit_trap_bb(TrapReason::Bounds, orig);
                self.seal(SirTerm::CheckedBounds {
                    idx: d_u64,
                    len: prem,
                    ok_next: ok,
                    trap_bb: trap,
                    orig,
                });
                self.switch_to(ok);
                let stride = array_stride(&elem_ty, self.structs).expect("stride");
                let stride_s = self.const_u64(stride);
                let byte_off = self.mul_u64(d_u64, stride_s);
                let new_addr = self.add_offset(paddr, byte_off);
                let new_rem = self.sub_u64(prem, d_u64);
                ValRepr::Ptr {
                    addr: new_addr,
                    rem: new_rem,
                    origin: porigin,
                    elem_ty,
                }
            }
            V3Expr::Slice {
                base,
                start,
                count,
                ty,
                ..
            } => {
                let (baddr, blen, elem_ty) = match base.ty() {
                    ResolvedType::Array(elem, n) => {
                        let p = self.lower_place(base);
                        let len = self.const_u64(n);
                        (p.addr, len, *elem)
                    }
                    ResolvedType::Slice { inner, .. } => match self.lower_expr(base) {
                        ValRepr::Slice { base: sb, len, .. } => (sb, len, *inner),
                        _ => panic!("expected slice"),
                    },
                    _ => panic!("invalid slice base"),
                };
                let (sv, ssc) = match self.lower_expr(start) {
                    ValRepr::Scalar(s, sc) => (s, sc),
                    _ => panic!("slice start scalar"),
                };
                let (cv, csc) = match self.lower_expr(count) {
                    ValRepr::Scalar(s, sc) => (s, sc),
                    _ => panic!("slice count scalar"),
                };
                let s_u64 = self.to_u64(sv, ssc);
                let c_u64 = self.to_u64(cv, csc);
                let ok = self.fresh_bb();
                let orig = self.fresh_orig();
                let trap = self.emit_trap_bb(TrapReason::Bounds, orig);
                self.seal(SirTerm::CheckedSlice {
                    avail_len: blen,
                    start: s_u64,
                    count: c_u64,
                    ok_next: ok,
                    trap_bb: trap,
                    orig,
                });
                self.switch_to(ok);
                let stride = array_stride(&elem_ty, self.structs).expect("stride");
                let stride_s = self.const_u64(stride);
                let byte_off = self.mul_u64(s_u64, stride_s);
                let new_base = self.add_offset(baddr, byte_off);
                let _ = ty;
                ValRepr::Slice {
                    base: new_base,
                    len: c_u64,
                    elem_ty,
                }
            }
            V3Expr::Len { slice } => match self.lower_expr(slice) {
                ValRepr::Slice { len, .. } => ValRepr::Scalar(len, ScalarType::U64),
                _ => panic!("len expects slice"),
            },
            V3Expr::RawAddress { ptr } => match self.lower_expr(ptr) {
                ValRepr::Ptr { addr, origin, .. } => ValRepr::Addr { raw: addr, origin },
                _ => panic!("raw_address expects ptr"),
            },
            V3Expr::Recover { addr, witness, .. } => {
                let (araw, aorig) = match self.lower_expr(addr) {
                    ValRepr::Addr { raw, origin } => (raw, origin),
                    _ => panic!("recover addr"),
                };
                let (waddr, wrem, worig, elem_ty) = match self.lower_expr(witness) {
                    ValRepr::Ptr {
                        addr,
                        rem,
                        origin,
                        elem_ty,
                    } => (addr, rem, origin, elem_ty),
                    _ => panic!("recover witness"),
                };
                let ok = self.fresh_bb();
                let orig = self.fresh_orig();
                let trap = self.emit_trap_bb(TrapReason::Origin, orig);
                self.seal(SirTerm::CheckedOrigin {
                    addr: araw,
                    witness_addr: waddr,
                    origin: aorig,
                    witness_origin: worig,
                    ok_next: ok,
                    trap_bb: trap,
                    orig,
                });
                self.switch_to(ok);
                ValRepr::Ptr {
                    addr: waddr,
                    rem: wrem,
                    origin: worig,
                    elem_ty,
                }
            }
            V3Expr::UnOp(op, inner, rty) => {
                let (s, _) = match self.lower_expr(inner) {
                    ValRepr::Scalar(s, sc) => (s, sc),
                    _ => panic!("unop scalar"),
                };
                let sc = rty.as_scalar().expect("scalar");
                match op {
                    UnOp::Neg => {
                        let dst = self.fresh_slot(sc);
                        let ok = self.fresh_bb();
                        let orig = self.fresh_orig();
                        let trap = self.emit_trap_bb(TrapReason::Overflow, orig);
                        self.seal(SirTerm::CheckedNeg {
                            dst,
                            src: s,
                            ty: sc,
                            ok_next: ok,
                            trap_bb: trap,
                            orig,
                        });
                        self.switch_to(ok);
                        ValRepr::Scalar(dst, sc)
                    }
                    UnOp::BitNot => {
                        let dst = self.fresh_slot(sc);
                        let orig = self.fresh_orig();
                        self.emit(SirInstr::BitNot {
                            dst,
                            src: s,
                            ty: sc,
                            orig,
                        });
                        ValRepr::Scalar(dst, sc)
                    }
                    UnOp::LogNot => {
                        let dst = self.fresh_slot(ScalarType::Bool);
                        let orig = self.fresh_orig();
                        self.emit(SirInstr::LogNot { dst, src: s, orig });
                        ValRepr::Scalar(dst, ScalarType::Bool)
                    }
                }
            }
            V3Expr::BinOp(op, lhs, rhs, op_ty, ret_ty) => {
                let (lv, _) = match self.lower_expr(lhs) {
                    ValRepr::Scalar(s, sc) => (s, sc),
                    _ => panic!("binop lhs"),
                };
                let (rv, _) = match self.lower_expr(rhs) {
                    ValRepr::Scalar(s, sc) => (s, sc),
                    _ => panic!("binop rhs"),
                };
                let rt = ret_ty.as_scalar().expect("scalar ret");
                let dst = self.fresh_slot(rt);
                let orig = self.fresh_orig();
                if matches!(
                    op,
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::Shl | BinOp::Shr
                ) {
                    let ok = self.fresh_bb();
                    let reason = match op {
                        BinOp::Div | BinOp::Rem => TrapReason::DivByZero,
                        BinOp::Shl | BinOp::Shr => TrapReason::ShiftOutOfRange,
                        _ => TrapReason::Overflow,
                    };
                    let trap = self.emit_trap_bb(reason, orig);
                    self.seal(SirTerm::CheckedBin {
                        dst,
                        op: *op,
                        lhs: lv,
                        rhs: rv,
                        op_ty: *op_ty,
                        ok_next: ok,
                        trap_bb: trap,
                        orig,
                    });
                    self.switch_to(ok);
                } else {
                    self.emit(SirInstr::PureBin {
                        dst,
                        op: *op,
                        lhs: lv,
                        rhs: rv,
                        op_ty: *op_ty,
                        orig,
                    });
                }
                ValRepr::Scalar(dst, rt)
            }
            V3Expr::Cast(inner, dst_ty) => {
                let (sv, _) = match self.lower_expr(inner) {
                    ValRepr::Scalar(s, sc) => (s, sc),
                    _ => panic!("cast scalar"),
                };
                let dst = self.fresh_slot(*dst_ty);
                let ok = self.fresh_bb();
                let orig = self.fresh_orig();
                let trap = self.emit_trap_bb(TrapReason::ConvOverflow, orig);
                self.seal(SirTerm::CheckedCast {
                    dst,
                    src: sv,
                    dst_ty: *dst_ty,
                    ok_next: ok,
                    trap_bb: trap,
                    orig,
                });
                self.switch_to(ok);
                ValRepr::Scalar(dst, *dst_ty)
            }
            V3Expr::Call(callee, args, rty) => {
                let flat_args = self.lower_call_args(args);
                let orig = self.fresh_orig();
                if *rty == ResolvedType::Scalar(ScalarType::Void) {
                    self.emit(SirInstr::Call {
                        dst: None,
                        callee: callee.clone(),
                        args: flat_args,
                        orig,
                    });
                    ValRepr::Void
                } else {
                    let sc = rty.as_scalar().unwrap_or(ScalarType::U64);
                    let dst = self.fresh_slot(sc);
                    self.emit(SirInstr::Call {
                        dst: Some(dst),
                        callee: callee.clone(),
                        args: flat_args,
                        orig,
                    });
                    ValRepr::Scalar(dst, sc)
                }
            }
        }
    }

    fn lower_call_args(&mut self, args: &[V3Expr]) -> Vec<SlotId> {
        let mut flat = Vec::new();
        for a in args {
            match self.lower_expr(a) {
                ValRepr::Scalar(s, _) => flat.push(s),
                ValRepr::Ptr { addr, .. } => flat.push(addr),
                ValRepr::Slice { base, len, .. } => {
                    flat.push(base);
                    flat.push(len);
                }
                ValRepr::Obj { addr, ty } => {
                    let (obj_id, _) = self.alloc_obj(&ty);
                    let copy_addr = self.fresh_slot(ScalarType::U64);
                    let orig = self.fresh_orig();
                    self.emit(SirInstr::AddrOfLocal {
                        dst: copy_addr,
                        obj_id,
                        orig,
                    });
                    self.copy_addr_to_addr(copy_addr, 0, addr, 0, &ty);
                    flat.push(copy_addr);
                }
                ValRepr::Addr { raw, .. } => flat.push(raw),
                ValRepr::Void => {}
            }
        }
        flat
    }

    fn assign_op_to_binop(op: AssignOp) -> Option<BinOp> {
        match op {
            AssignOp::AddAssign => Some(BinOp::Add),
            AssignOp::SubAssign => Some(BinOp::Sub),
            AssignOp::MulAssign => Some(BinOp::Mul),
            AssignOp::DivAssign => Some(BinOp::Div),
            AssignOp::RemAssign => Some(BinOp::Rem),
            AssignOp::BitAndAssign => Some(BinOp::BitAnd),
            AssignOp::BitOrAssign => Some(BinOp::BitOr),
            AssignOp::BitXorAssign => Some(BinOp::BitXor),
            AssignOp::ShlAssign => Some(BinOp::Shl),
            AssignOp::ShrAssign => Some(BinOp::Shr),
            AssignOp::Assign => None,
        }
    }

    fn lower_stmts(&mut self, stmts: &[V3Stmt]) {
        for s in stmts {
            if self.terminated && !matches!(s, V3Stmt::Label(_)) {
                continue;
            }
            self.lower_stmt(s);
        }
    }

    fn lower_stmt(&mut self, s: &V3Stmt) {
        match s {
            V3Stmt::Decl { id, ty, init, .. } => {
                let needs_stack = ty.is_aggregate() || self.addr_taken.contains(id);
                if needs_stack {
                    let (obj_id, origin_id) = self.alloc_obj(ty);
                    if let Some(e) = init {
                        let ev = self.lower_expr(e);
                        let addr = self.fresh_slot(ScalarType::U64);
                        let orig = self.fresh_orig();
                        self.emit(SirInstr::AddrOfLocal {
                            dst: addr,
                            obj_id,
                            orig,
                        });
                        self.copy_value_to_addr(addr, 0, ty, &ev);
                    }
                    self.set_binding(
                        *id,
                        BindingLoc::Stack {
                            obj_id,
                            origin_id,
                            ty: ty.clone(),
                        },
                    );
                } else {
                    match ty {
                        ResolvedType::Scalar(sc) => {
                            let slot = self.fresh_slot(*sc);
                            if let Some(e) = init {
                                if let ValRepr::Scalar(s, _) = self.lower_expr(e) {
                                    let orig = self.fresh_orig();
                                    self.emit(SirInstr::Copy {
                                        dst: slot,
                                        src: s,
                                        orig,
                                    });
                                }
                            }
                            self.set_binding(*id, BindingLoc::Reg { slot, ty: *sc });
                        }
                        ResolvedType::Ptr { inner, .. } => {
                            if let Some(e) = init {
                                if let ValRepr::Ptr {
                                    addr,
                                    rem,
                                    origin,
                                    elem_ty,
                                } = self.lower_expr(e)
                                {
                                    self.set_binding(
                                        *id,
                                        BindingLoc::Ptr {
                                            addr,
                                            rem,
                                            origin,
                                            elem_ty,
                                        },
                                    );
                                }
                            } else {
                                let z = self.const_u64(0);
                                self.set_binding(
                                    *id,
                                    BindingLoc::Ptr {
                                        addr: z,
                                        rem: z,
                                        origin: z,
                                        elem_ty: inner.as_ref().clone(),
                                    },
                                );
                            }
                        }
                        ResolvedType::Addr => {
                            if let Some(e) = init {
                                if let ValRepr::Addr { raw, origin } = self.lower_expr(e) {
                                    self.set_binding(*id, BindingLoc::Addr { raw, origin });
                                }
                            }
                        }
                        ResolvedType::Slice { inner, .. } => {
                            if let Some(e) = init {
                                if let ValRepr::Slice {
                                    base,
                                    len,
                                    elem_ty,
                                } = self.lower_expr(e)
                                {
                                    self.set_binding(
                                        *id,
                                        BindingLoc::Slice { base, len, elem_ty },
                                    );
                                }
                            } else {
                                let z = self.const_u64(0);
                                self.set_binding(
                                    *id,
                                    BindingLoc::Slice {
                                        base: z,
                                        len: z,
                                        elem_ty: inner.as_ref().clone(),
                                    },
                                );
                            }
                        }
                        _ => {}
                    }
                }
            }
            V3Stmt::Assign { id, op, val, ty } => {
                let ev = self.lower_expr(val);
                let loc = self.lookup(*id);
                match loc {
                    BindingLoc::Stack { obj_id, .. } => {
                        let addr = self.fresh_slot(ScalarType::U64);
                        let orig = self.fresh_orig();
                        self.emit(SirInstr::AddrOfLocal {
                            dst: addr,
                            obj_id,
                            orig,
                        });
                        if let Some(bop) = Self::assign_op_to_binop(*op) {
                            let sc = ty.as_scalar().expect("compound scalar");
                            let old = self.fresh_slot(sc);
                            let orig2 = self.fresh_orig();
                            self.emit(SirInstr::LoadMem {
                                dst: old,
                                addr,
                                offset: 0,
                                ty: sc,
                                orig: orig2,
                            });
                            let rhs = match ev {
                                ValRepr::Scalar(s, _) => s,
                                _ => panic!("compound rhs"),
                            };
                            let res = self.emit_checked_or_pure(bop, old, rhs, sc);
                            let orig3 = self.fresh_orig();
                            self.emit(SirInstr::StoreMem {
                                addr,
                                offset: 0,
                                src: res,
                                ty: sc,
                                orig: orig3,
                            });
                        } else {
                            self.copy_value_to_addr(addr, 0, ty, &ev);
                        }
                    }
                    BindingLoc::Reg { slot, ty: sc } => {
                        let rhs = match ev {
                            ValRepr::Scalar(s, _) => s,
                            _ => panic!("scalar assign"),
                        };
                        if let Some(bop) = Self::assign_op_to_binop(*op) {
                            let res = self.emit_checked_or_pure(bop, slot, rhs, sc);
                            let orig = self.fresh_orig();
                            self.emit(SirInstr::Copy {
                                dst: slot,
                                src: res,
                                orig,
                            });
                        } else {
                            let orig = self.fresh_orig();
                            self.emit(SirInstr::Copy {
                                dst: slot,
                                src: rhs,
                                orig,
                            });
                        }
                    }
                    BindingLoc::Ptr { .. } => {
                        if let ValRepr::Ptr {
                            addr,
                            rem,
                            origin,
                            elem_ty,
                        } = ev
                        {
                            self.set_binding(
                                *id,
                                BindingLoc::Ptr {
                                    addr,
                                    rem,
                                    origin,
                                    elem_ty,
                                },
                            );
                        }
                    }
                    BindingLoc::Addr { .. } => {
                        if let ValRepr::Addr { raw, origin } = ev {
                            self.set_binding(*id, BindingLoc::Addr { raw, origin });
                        }
                    }
                    BindingLoc::Slice { .. } => {
                        if let ValRepr::Slice { base, len, elem_ty } = ev {
                            self.set_binding(*id, BindingLoc::Slice { base, len, elem_ty });
                        }
                    }
                    BindingLoc::ParamAddr { .. } => {}
                }
            }
            V3Stmt::AssignPlace {
                target,
                op,
                val,
                ty,
            } => {
                // Evaluate target place ONCE (including bounds check) before RHS!
                let p = self.lower_place(target);
                let ev = self.lower_expr(val);
                if let Some(bop) = Self::assign_op_to_binop(*op) {
                    let sc = ty.as_scalar().expect("compound scalar");
                    let old = self.fresh_slot(sc);
                    let orig1 = self.fresh_orig();
                    self.emit(SirInstr::LoadMem {
                        dst: old,
                        addr: p.addr,
                        offset: 0,
                        ty: sc,
                        orig: orig1,
                    });
                    let rhs = match ev {
                        ValRepr::Scalar(s, _) => s,
                        _ => panic!("compound rhs"),
                    };
                    let res = self.emit_checked_or_pure(bop, old, rhs, sc);
                    let orig2 = self.fresh_orig();
                    self.emit(SirInstr::StoreMem {
                        addr: p.addr,
                        offset: 0,
                        src: res,
                        ty: sc,
                        orig: orig2,
                    });
                } else {
                    self.copy_value_to_addr(p.addr, 0, ty, &ev);
                }
            }
            V3Stmt::Store { ptr, val } => {
                let pv = self.lower_expr(ptr);
                let ev = self.lower_expr(val);
                let (paddr, elem_ty) = match pv {
                    ValRepr::Ptr { addr, elem_ty, .. } => (addr, elem_ty),
                    _ => panic!("store expects ptr"),
                };
                self.copy_value_to_addr(paddr, 0, &elem_ty, &ev);
            }
            V3Stmt::Unsafe(body) => self.lower_stmts(body),
            V3Stmt::If {
                branches,
                else_body,
            } => {
                let join_bb = self.fresh_bb();
                for (cond, body) in branches {
                    let cv = match self.lower_expr(cond) {
                        ValRepr::Scalar(s, _) => s,
                        _ => panic!("cond bool"),
                    };
                    let then_bb = self.fresh_bb();
                    let next_bb = self.fresh_bb();
                    let orig = self.fresh_orig();
                    self.seal(SirTerm::Branch {
                        cond: cv,
                        then_bb,
                        else_bb: next_bb,
                        orig,
                    });
                    self.switch_to(then_bb);
                    self.lower_stmts(body);
                    if !self.terminated {
                        let o = self.fresh_orig();
                        self.seal(SirTerm::Goto {
                            target: join_bb,
                            orig: o,
                        });
                    }
                    self.switch_to(next_bb);
                }
                if let Some(eb) = else_body {
                    self.lower_stmts(eb);
                }
                if !self.terminated {
                    let o = self.fresh_orig();
                    self.seal(SirTerm::Goto {
                        target: join_bb,
                        orig: o,
                    });
                }
                self.switch_to(join_bb);
            }
            V3Stmt::While { cond, body } => {
                let hdr_bb = self.fresh_bb();
                let body_bb = self.fresh_bb();
                let exit_bb = self.fresh_bb();
                let o = self.fresh_orig();
                self.seal(SirTerm::Goto {
                    target: hdr_bb,
                    orig: o,
                });
                self.switch_to(hdr_bb);
                let cv = match self.lower_expr(cond) {
                    ValRepr::Scalar(s, _) => s,
                    _ => panic!("while cond bool"),
                };
                let o2 = self.fresh_orig();
                self.seal(SirTerm::Branch {
                    cond: cv,
                    then_bb: body_bb,
                    else_bb: exit_bb,
                    orig: o2,
                });
                self.switch_to(body_bb);
                self.loop_targets.push(LoopTargets {
                    break_bb: exit_bb,
                    cont_bb: hdr_bb,
                });
                self.lower_stmts(body);
                self.loop_targets.pop();
                if !self.terminated {
                    let o3 = self.fresh_orig();
                    self.seal(SirTerm::Goto {
                        target: hdr_bb,
                        orig: o3,
                    });
                }
                self.switch_to(exit_bb);
            }
            V3Stmt::Break => {
                if let Some(t) = self.loop_targets.last() {
                    let target = t.break_bb;
                    let orig = self.fresh_orig();
                    self.seal(SirTerm::Goto { target, orig });
                }
            }
            V3Stmt::Continue => {
                if let Some(t) = self.loop_targets.last() {
                    let target = t.cont_bb;
                    let orig = self.fresh_orig();
                    self.seal(SirTerm::Goto { target, orig });
                }
            }
            V3Stmt::Label(name) => {
                if let Some((_, bb)) = self.label_bbs.iter().find(|(n, _)| n == name) {
                    let target = *bb;
                    if !self.terminated {
                        let orig = self.fresh_orig();
                        self.seal(SirTerm::Goto { target, orig });
                    }
                    self.switch_to(target);
                }
            }
            V3Stmt::Jump(name) => {
                if let Some((_, bb)) = self.label_bbs.iter().find(|(n, _)| n == name) {
                    let target = *bb;
                    let orig = self.fresh_orig();
                    self.seal(SirTerm::Goto { target, orig });
                }
            }
            V3Stmt::Return(None) => {
                let orig = self.fresh_orig();
                self.seal(SirTerm::Ret { val: None, orig });
            }
            V3Stmt::Return(Some(e)) => {
                let rv = self.lower_expr(e);
                let orig = self.fresh_orig();
                let val = match rv {
                    ValRepr::Scalar(s, _) => Some(s),
                    ValRepr::Ptr { addr, .. } | ValRepr::Obj { addr, .. } => Some(addr),
                    ValRepr::Addr { raw, .. } => Some(raw),
                    ValRepr::Slice { base, .. } => Some(base),
                    ValRepr::Void => None,
                };
                self.seal(SirTerm::Ret { val, orig });
            }
            V3Stmt::CallStmt { callee, args } => {
                let flat = self.lower_call_args(args);
                let orig = self.fresh_orig();
                self.emit(SirInstr::Call {
                    dst: None,
                    callee: callee.clone(),
                    args: flat,
                    orig,
                });
            }
        }
    }

    fn emit_checked_or_pure(
        &mut self,
        op: BinOp,
        lhs: SlotId,
        rhs: SlotId,
        ty: ScalarType,
    ) -> SlotId {
        let dst = self.fresh_slot(ty);
        let orig = self.fresh_orig();
        if matches!(
            op,
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::Shl | BinOp::Shr
        ) {
            let ok = self.fresh_bb();
            let reason = match op {
                BinOp::Div | BinOp::Rem => TrapReason::DivByZero,
                BinOp::Shl | BinOp::Shr => TrapReason::ShiftOutOfRange,
                _ => TrapReason::Overflow,
            };
            let trap = self.emit_trap_bb(reason, orig);
            self.seal(SirTerm::CheckedBin {
                dst,
                op,
                lhs,
                rhs,
                op_ty: ty,
                ok_next: ok,
                trap_bb: trap,
                orig,
            });
            self.switch_to(ok);
        } else {
            self.emit(SirInstr::PureBin {
                dst,
                op,
                lhs,
                rhs,
                op_ty: ty,
                orig,
            });
        }
        dst
    }
}

fn collect_addr_taken_expr(e: &V3Expr, out: &mut Vec<BindingId>) {
    match e {
        V3Expr::AddrOf { root, place, .. } => {
            if !out.contains(root) {
                out.push(*root);
            }
            collect_addr_taken_expr(place, out);
        }
        V3Expr::Slice { base, start, count, root, .. } => {
            if let Some(r) = root {
                if !out.contains(r) {
                    out.push(*r);
                }
            }
            collect_addr_taken_expr(base, out);
            collect_addr_taken_expr(start, out);
            collect_addr_taken_expr(count, out);
        }
        V3Expr::ArrayLit(es, _) => es.iter().for_each(|x| collect_addr_taken_expr(x, out)),
        V3Expr::StructLit { fields, .. } => {
            fields.iter().for_each(|(_, x)| collect_addr_taken_expr(x, out))
        }
        V3Expr::Field { base, .. } | V3Expr::Load { ptr: base, .. } | V3Expr::Len { slice: base } | V3Expr::RawAddress { ptr: base } => {
            collect_addr_taken_expr(base, out)
        }
        V3Expr::Index { base, idx, .. } | V3Expr::Offset { ptr: base, delta: idx, .. } => {
            collect_addr_taken_expr(base, out);
            collect_addr_taken_expr(idx, out);
        }
        V3Expr::Recover { addr, witness, .. } => {
            collect_addr_taken_expr(addr, out);
            collect_addr_taken_expr(witness, out);
        }
        V3Expr::UnOp(_, a, _) | V3Expr::Cast(a, _) => collect_addr_taken_expr(a, out),
        V3Expr::BinOp(_, a, b, _, _) => {
            collect_addr_taken_expr(a, out);
            collect_addr_taken_expr(b, out);
        }
        V3Expr::Call(_, args, _) => args.iter().for_each(|x| collect_addr_taken_expr(x, out)),
        V3Expr::IntLit(_, _) | V3Expr::BoolLit(_) | V3Expr::Var(_, _) => {}
    }
}

fn collect_addr_taken_stmts(stmts: &[V3Stmt], out: &mut Vec<BindingId>) {
    for s in stmts {
        match s {
            V3Stmt::Decl { init: Some(e), .. }
            | V3Stmt::Assign { val: e, .. }
            | V3Stmt::Return(Some(e)) => collect_addr_taken_expr(e, out),
            V3Stmt::AssignPlace { target, val, .. } => {
                collect_addr_taken_expr(target, out);
                collect_addr_taken_expr(val, out);
            }
            V3Stmt::Store { ptr, val } => {
                collect_addr_taken_expr(ptr, out);
                collect_addr_taken_expr(val, out);
            }
            V3Stmt::If {
                branches,
                else_body,
            } => {
                for (c, b) in branches {
                    collect_addr_taken_expr(c, out);
                    collect_addr_taken_stmts(b, out);
                }
                if let Some(eb) = else_body {
                    collect_addr_taken_stmts(eb, out);
                }
            }
            V3Stmt::While { cond, body } => {
                collect_addr_taken_expr(cond, out);
                collect_addr_taken_stmts(body, out);
            }
            V3Stmt::Unsafe(body) => collect_addr_taken_stmts(body, out),
            V3Stmt::CallStmt { args, .. } => {
                args.iter().for_each(|x| collect_addr_taken_expr(x, out))
            }
            _ => {}
        }
    }
}

fn collect_labels_v3(stmts: &[V3Stmt], out: &mut Vec<String>) {
    for s in stmts {
        match s {
            V3Stmt::Label(n) => {
                if !out.contains(n) {
                    out.push(n.clone());
                }
            }
            V3Stmt::If {
                branches,
                else_body,
            } => {
                for (_, b) in branches {
                    collect_labels_v3(b, out);
                }
                if let Some(eb) = else_body {
                    collect_labels_v3(eb, out);
                }
            }
            V3Stmt::While { body, .. } | V3Stmt::Unsafe(body) => collect_labels_v3(body, out),
            _ => {}
        }
    }
}

pub fn lower_v3_fn(f: &V3Fn, structs: &[StructLayout]) -> SirFn {
    let mut addr_taken = Vec::new();
    collect_addr_taken_stmts(&f.body, &mut addr_taken);
    let mut labels = Vec::new();
    collect_labels_v3(&f.body, &mut labels);

    let mut st = V3Lower {
        structs,
        addr_taken,
        next_slot: 0,
        next_bb: 1,
        next_orig: 1,
        next_obj_id: 0,
        next_origin_num: 1,
        slot_types: Vec::new(),
        stack_objs: Vec::new(),
        blocks: Vec::new(),
        cur_bb: 0,
        cur_instrs: Vec::new(),
        terminated: false,
        bindings: Vec::new(),
        label_bbs: Vec::new(),
        loop_targets: Vec::new(),
    };
    for name in labels {
        let bb = st.fresh_bb();
        st.label_bbs.push((name, bb));
    }

    let mut sir_params = Vec::new();
    for (bid, pty) in &f.params {
        match pty {
            ResolvedType::Scalar(sc) => {
                let s = st.fresh_slot(*sc);
                sir_params.push((s, *sc));
                st.set_binding(*bid, BindingLoc::Reg { slot: s, ty: *sc });
            }
            ResolvedType::Ptr { inner, .. } => {
                let addr = st.fresh_slot(ScalarType::U64);
                sir_params.push((addr, ScalarType::U64));
                let rem = st.const_u64(1);
                let orig_num = st.next_origin_num;
                st.next_origin_num += 1;
                let origin = st.const_u64(orig_num);
                st.set_binding(
                    *bid,
                    BindingLoc::Ptr {
                        addr,
                        rem,
                        origin,
                        elem_ty: inner.as_ref().clone(),
                    },
                );
            }
            ResolvedType::Slice { inner, .. } => {
                let base = st.fresh_slot(ScalarType::U64);
                let len = st.fresh_slot(ScalarType::U64);
                sir_params.push((base, ScalarType::U64));
                sir_params.push((len, ScalarType::U64));
                st.set_binding(
                    *bid,
                    BindingLoc::Slice {
                        base,
                        len,
                        elem_ty: inner.as_ref().clone(),
                    },
                );
            }
            ResolvedType::Addr => {
                let raw = st.fresh_slot(ScalarType::U64);
                sir_params.push((raw, ScalarType::U64));
                let origin = st.const_u64(0);
                st.set_binding(*bid, BindingLoc::Addr { raw, origin });
            }
            ResolvedType::Struct(_) | ResolvedType::Array(_, _) => {
                let addr = st.fresh_slot(ScalarType::U64);
                sir_params.push((addr, ScalarType::U64));
                let origin_id = st.next_origin_num;
                st.next_origin_num += 1;
                st.set_binding(
                    *bid,
                    BindingLoc::ParamAddr {
                        addr,
                        origin_id,
                        ty: pty.clone(),
                    },
                );
            }
        }
    }

    st.lower_stmts(&f.body);
    if !st.terminated {
        let orig = st.fresh_orig();
        st.seal(SirTerm::Ret { val: None, orig });
    }
    let ret_ty = f.ret_ty.as_scalar().unwrap_or(ScalarType::U64);
    SirFn {
        name: f.name.clone(),
        params: sir_params,
        ret_ty,
        slot_types: st.slot_types,
        stack_objs: st.stack_objs,
        entry: 0,
        blocks: st.blocks,
    }
}

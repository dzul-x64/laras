//! Shared CFG-based NLL borrow, alias, and escape checker (`no_std` + `alloc`).
//!
//! Single semantic authority consumed by both the single-file v0.3 checker
//! (`semantic/src/v3.rs`) and the multi-module project checker (`cli/src/project.rs`).

use alloc::collections::{BTreeSet, VecDeque};
use alloc::vec;
use alloc::vec::Vec;

use crate::check::{BindingId, SemError, SemErrorKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Loan {
    pub holder: BindingId,
    pub root: BindingId,
    pub is_mut: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoanCopy {
    pub dst: BindingId,
    pub src: BindingId,
    pub dst_is_mut: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallArgLoan {
    Temp { root: BindingId, is_mut: bool },
    Holder { holder: BindingId, is_mut: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscapeRef {
    TempLocal(BindingId),
    Holder(BindingId),
}

#[derive(Clone, Debug, Default)]
pub struct BorrowCfgNode {
    pub succs: Vec<usize>,
    pub uses: Vec<BindingId>,
    pub defs: Vec<BindingId>,
    pub owner_reads: Vec<BindingId>,
    pub owner_writes: Vec<BindingId>,
    pub creates_loan: Option<Loan>,
    pub copy_loan: Option<LoanCopy>,
    pub temp_borrows: Vec<(BindingId, bool)>,
    pub call_arg_groups: Vec<Vec<CallArgLoan>>,
    pub escapes: Vec<EscapeRef>,
    pub creates_owner: Option<BindingId>,
    pub consumes_owner: Vec<BindingId>,
    pub uses_owner: Vec<BindingId>,
    pub is_normal_exit: bool,
    pub creates_result: Vec<BindingId>,
    pub handles_result: Vec<BindingId>,
}

#[derive(Clone, Debug, Default)]
pub struct BorrowCfg {
    pub entry: Option<usize>,
    pub nodes: Vec<BorrowCfgNode>,
    pub param_ids: Vec<BindingId>,
}

pub fn check_borrow_cfg(cfg: &BorrowCfg) -> Result<(), SemError> {
    let nlen = cfg.nodes.len();
    let Some(entry) = cfg.entry else {
        return Ok(());
    };
    if nlen == 0 || entry >= nlen {
        return Ok(());
    }

    // 1. Reachability from entry (ignores dead code after return/break/continue).
    let mut reachable = vec![false; nlen];
    let mut rqueue = VecDeque::new();
    reachable[entry] = true;
    rqueue.push_back(entry);
    while let Some(u) = rqueue.pop_front() {
        for &s in &cfg.nodes[u].succs {
            if s < nlen && !reachable[s] {
                reachable[s] = true;
                rqueue.push_back(s);
            }
        }
    }

    // 2. Predecessor lists restricted to reachable predecessors.
    let mut preds: Vec<Vec<usize>> = vec![Vec::new(); nlen];
    for i in 0..nlen {
        if !reachable[i] {
            continue;
        }
        for &s in &cfg.nodes[i].succs {
            if s < nlen && reachable[s] && !preds[s].contains(&i) {
                preds[s].push(i);
            }
        }
    }

    // 3. Forward reaching loans via finite worklist.
    let mut reach_in: Vec<BTreeSet<Loan>> = vec![BTreeSet::new(); nlen];
    let mut reach_out: Vec<BTreeSet<Loan>> = vec![BTreeSet::new(); nlen];
    let mut fqueue: VecDeque<usize> = VecDeque::new();
    let mut in_fqueue = vec![false; nlen];
    for i in 0..nlen {
        if reachable[i] {
            fqueue.push_back(i);
            in_fqueue[i] = true;
        }
    }
    while let Some(i) = fqueue.pop_front() {
        in_fqueue[i] = false;
        let mut new_in: BTreeSet<Loan> = BTreeSet::new();
        for &p in &preds[i] {
            new_in.extend(reach_out[p].iter().copied());
        }
        let node = &cfg.nodes[i];
        let mut new_out: BTreeSet<Loan> = new_in
            .iter()
            .copied()
            .filter(|l| !node.defs.contains(&l.holder))
            .collect();
        if let Some(l) = node.creates_loan {
            new_out.insert(l);
        }
        if let Some(cp) = node.copy_loan {
            for l in &new_in {
                if l.holder == cp.src {
                    new_out.insert(Loan {
                        holder: cp.dst,
                        root: l.root,
                        is_mut: l.is_mut && cp.dst_is_mut,
                    });
                }
            }
        }
        if new_in != reach_in[i] || new_out != reach_out[i] {
            reach_in[i] = new_in;
            reach_out[i] = new_out;
            for &s in &node.succs {
                if s < nlen && reachable[s] && !in_fqueue[s] {
                    fqueue.push_back(s);
                    in_fqueue[s] = true;
                }
            }
        }
    }

    // 4. Backward liveness via finite worklist.
    let mut live_in: Vec<BTreeSet<BindingId>> = vec![BTreeSet::new(); nlen];
    let mut live_out: Vec<BTreeSet<BindingId>> = vec![BTreeSet::new(); nlen];
    let mut bqueue: VecDeque<usize> = VecDeque::new();
    let mut in_bqueue = vec![false; nlen];
    for i in (0..nlen).rev() {
        if reachable[i] {
            bqueue.push_back(i);
            in_bqueue[i] = true;
        }
    }
    while let Some(i) = bqueue.pop_front() {
        in_bqueue[i] = false;
        let node = &cfg.nodes[i];
        let mut new_out: BTreeSet<BindingId> = BTreeSet::new();
        for &s in &node.succs {
            if s < nlen && reachable[s] {
                new_out.extend(live_in[s].iter().copied());
            }
        }
        let mut new_in: BTreeSet<BindingId> = node.uses.iter().copied().collect();
        for &v in &new_out {
            if !node.defs.contains(&v) {
                new_in.insert(v);
            }
        }
        if new_in != live_in[i] || new_out != live_out[i] {
            live_in[i] = new_in;
            live_out[i] = new_out;
            for &p in &preds[i] {
                if !in_bqueue[p] {
                    bqueue.push_back(p);
                    in_bqueue[p] = true;
                }
            }
        }
    }

    // 5. Check conflicts and escapes at every reachable node.
    for i in 0..nlen {
        if !reachable[i] {
            continue;
        }
        let node = &cfg.nodes[i];
        let active_in: Vec<Loan> = reach_in[i]
            .iter()
            .copied()
            .filter(|l| live_in[i].contains(&l.holder))
            .collect();

        // Rule 1: Simultaneous temporary borrows in the same expression/call.
        for a in 0..node.temp_borrows.len() {
            for b in (a + 1)..node.temp_borrows.len() {
                let (ra, ma) = node.temp_borrows[a];
                let (rb, mb) = node.temp_borrows[b];
                if ra == rb && (ma || mb) {
                    return Err(SemError::new(
                        SemErrorKind::AliasConflict,
                        "simultaneous conflicting mutable borrows of same object",
                    ));
                }
            }
        }

        // Rule 2: Simultaneous call-argument loans (Temp/Holder combinations).
        for group in &node.call_arg_groups {
            let mut resolved: Vec<(BindingId, bool)> = Vec::new();
            for item in group {
                match *item {
                    CallArgLoan::Temp { root, is_mut } => resolved.push((root, is_mut)),
                    CallArgLoan::Holder { holder, is_mut } => {
                        for l in &reach_in[i] {
                            if l.holder == holder {
                                resolved.push((l.root, l.is_mut && is_mut));
                            }
                        }
                    }
                }
            }
            for a in 0..resolved.len() {
                for b in (a + 1)..resolved.len() {
                    let (ra, ma) = resolved[a];
                    let (rb, mb) = resolved[b];
                    if ra == rb && (ma || mb) {
                        return Err(SemError::new(
                            SemErrorKind::AliasConflict,
                            "simultaneous conflicting call-argument loans of same object",
                        ));
                    }
                }
            }
        }

        // Rule 3: Temporary borrows vs active reaching loans.
        for &(tr, tm) in &node.temp_borrows {
            for act in &active_in {
                if act.root == tr && (act.is_mut || tm) {
                    return Err(SemError::new(
                        SemErrorKind::AliasConflict,
                        "temporary borrow conflicts with active loan of same object",
                    ));
                }
            }
        }

        // Rule 4: New loan created at node i vs active reaching loans.
        if let Some(new_l) = node.creates_loan {
            for act in &active_in {
                if act.root == new_l.root && (act.is_mut || new_l.is_mut) {
                    return Err(SemError::new(
                        SemErrorKind::AliasConflict,
                        "overlapping conflicting borrow of same object",
                    ));
                }
            }
        }

        // Rule 5: Copying an exclusive loan while source remains live after node i.
        if let Some(cp) = node.copy_loan {
            if cp.dst_is_mut && live_out[i].contains(&cp.src) && !node.defs.contains(&cp.src) {
                if reach_in[i]
                    .iter()
                    .any(|l| l.holder == cp.src && l.is_mut)
                {
                    return Err(SemError::new(
                        SemErrorKind::AliasConflict,
                        "cannot duplicate exclusive borrow while source remains live",
                    ));
                }
            }
        }

        // Rule 6: Owner writes vs any active loan.
        for &w in &node.owner_writes {
            if active_in.iter().any(|l| l.root == w) {
                return Err(SemError::new(
                    SemErrorKind::AliasConflict,
                    "cannot mutate owner while borrowed",
                ));
            }
        }

        // Rule 7: Owner reads vs any active exclusive loan.
        for &r in &node.owner_reads {
            if active_in.iter().any(|l| l.root == r && l.is_mut) {
                return Err(SemError::new(
                    SemErrorKind::AliasConflict,
                    "cannot read owner while mutably borrowed",
                ));
            }
        }

        // Rule 8: Local loan escapes.
        for esc in &node.escapes {
            match *esc {
                EscapeRef::TempLocal(root) => {
                    if !cfg.param_ids.contains(&root) {
                        return Err(SemError::new(
                            SemErrorKind::LifetimeEscape,
                            "pointer to local variable cannot escape",
                        ));
                    }
                }
                EscapeRef::Holder(h) => {
                    if reach_in[i]
                        .iter()
                        .any(|l| l.holder == h && !cfg.param_ids.contains(&l.root))
                    {
                        return Err(SemError::new(
                            SemErrorKind::LifetimeEscape,
                            "pointer to local variable cannot escape",
                        ));
                    }
                }
            }
        }
    }

    // 6. Forward linear-resource ownership dataflow (v0.5 file/heap handles).
    // Tracks live (unconsumed) and possibly-consumed linear owners across all reachable paths.
    let has_ownership = cfg.nodes.iter().any(|n| {
        n.creates_owner.is_some()
            || !n.consumes_owner.is_empty()
            || !n.uses_owner.is_empty()
            || n.is_normal_exit
    });
    if has_ownership {
        let mut own_live_in: Vec<BTreeSet<BindingId>> = vec![BTreeSet::new(); nlen];
        let mut own_live_out: Vec<BTreeSet<BindingId>> = vec![BTreeSet::new(); nlen];
        let mut cons_in: Vec<BTreeSet<BindingId>> = vec![BTreeSet::new(); nlen];
        let mut cons_out: Vec<BTreeSet<BindingId>> = vec![BTreeSet::new(); nlen];
        let mut oqueue: VecDeque<usize> = VecDeque::new();
        let mut in_oqueue = vec![false; nlen];
        for i in 0..nlen {
            if reachable[i] {
                oqueue.push_back(i);
                in_oqueue[i] = true;
            }
        }
        while let Some(i) = oqueue.pop_front() {
            in_oqueue[i] = false;
            let mut new_lin: BTreeSet<BindingId> = BTreeSet::new();
            let mut new_cin: BTreeSet<BindingId> = BTreeSet::new();
            for &p in &preds[i] {
                new_lin.extend(own_live_out[p].iter().copied());
                new_cin.extend(cons_out[p].iter().copied());
            }
            let node = &cfg.nodes[i];
            let mut new_lout = new_lin.clone();
            let mut new_cout = new_cin.clone();
            if let Some(b) = node.creates_owner {
                new_lout.insert(b);
                new_cout.remove(&b);
            }
            for &b in &node.consumes_owner {
                new_lout.remove(&b);
                new_cout.insert(b);
            }
            if new_lin != own_live_in[i]
                || new_lout != own_live_out[i]
                || new_cin != cons_in[i]
                || new_cout != cons_out[i]
            {
                own_live_in[i] = new_lin;
                own_live_out[i] = new_lout;
                cons_in[i] = new_cin;
                cons_out[i] = new_cout;
                for &s in &node.succs {
                    if s < nlen && reachable[s] && !in_oqueue[s] {
                        oqueue.push_back(s);
                        in_oqueue[s] = true;
                    }
                }
            }
        }

        for i in 0..nlen {
            if !reachable[i] {
                continue;
            }
            let node = &cfg.nodes[i];
            let mut cur_live = own_live_in[i].clone();
            let mut cur_cons = cons_in[i].clone();
            if let Some(b) = node.creates_owner {
                cur_live.insert(b);
                cur_cons.remove(&b);
            }
            for &b in &node.uses_owner {
                if cur_cons.contains(&b) {
                    return Err(SemError::new(
                        SemErrorKind::LifetimeEscape,
                        "CONSUMED: resource used after close/free",
                    ));
                }
            }
            for &b in &node.consumes_owner {
                if cur_cons.contains(&b) {
                    return Err(SemError::new(
                        SemErrorKind::LifetimeEscape,
                        "CONSUMED: resource closed or freed more than once",
                    ));
                }
                // Check if any slice/ref loan derived from `b` is still live AFTER this consume.
                if reach_in[i]
                    .iter()
                    .any(|l| l.root == b && live_out[i].contains(&l.holder))
                {
                    return Err(SemError::new(
                        SemErrorKind::LifetimeEscape,
                        "LIFETIME: borrow of resource remains live after free/close",
                    ));
                }
                cur_live.remove(&b);
                cur_cons.insert(b);
            }
            if node.is_normal_exit && !cur_live.is_empty() {
                return Err(SemError::new(
                    SemErrorKind::LifetimeEscape,
                    "LEAK: linear resource still live at normal exit",
                ));
            }
        }
    }

    // 7. Forward fallible Result obligation & consumption dataflow (v0.5).
    // Tracks may-pending unhandled Result bindings and may-consumed (matched/moved) Result bindings.
    let has_results = cfg
        .nodes
        .iter()
        .any(|n| !n.creates_result.is_empty() || !n.handles_result.is_empty());
    if has_results {
        let mut res_in: Vec<BTreeSet<BindingId>> = vec![BTreeSet::new(); nlen];
        let mut res_out: Vec<BTreeSet<BindingId>> = vec![BTreeSet::new(); nlen];
        let mut res_cons_in: Vec<BTreeSet<BindingId>> = vec![BTreeSet::new(); nlen];
        let mut res_cons_out: Vec<BTreeSet<BindingId>> = vec![BTreeSet::new(); nlen];
        let mut rqueue: VecDeque<usize> = VecDeque::new();
        let mut in_rqueue = vec![false; nlen];
        for i in 0..nlen {
            if reachable[i] {
                rqueue.push_back(i);
                in_rqueue[i] = true;
            }
        }
        while let Some(i) = rqueue.pop_front() {
            in_rqueue[i] = false;
            let mut new_in: BTreeSet<BindingId> = BTreeSet::new();
            let mut new_cin: BTreeSet<BindingId> = BTreeSet::new();
            for &p in &preds[i] {
                new_in.extend(res_out[p].iter().copied());
                new_cin.extend(res_cons_out[p].iter().copied());
            }
            let node = &cfg.nodes[i];
            let mut new_out = new_in.clone();
            let mut new_cout = new_cin.clone();
            for &b in &node.handles_result {
                new_out.remove(&b);
                new_cout.insert(b);
            }
            for &b in &node.creates_result {
                new_out.insert(b);
                new_cout.remove(&b);
            }
            if new_in != res_in[i]
                || new_out != res_out[i]
                || new_cin != res_cons_in[i]
                || new_cout != res_cons_out[i]
            {
                res_in[i] = new_in;
                res_out[i] = new_out;
                res_cons_in[i] = new_cin;
                res_cons_out[i] = new_cout;
                for &s in &node.succs {
                    if s < nlen && reachable[s] && !in_rqueue[s] {
                        rqueue.push_back(s);
                        in_rqueue[s] = true;
                    }
                }
            }
        }

        for i in 0..nlen {
            if !reachable[i] {
                continue;
            }
            let node = &cfg.nodes[i];
            for &b in &node.handles_result {
                if res_cons_in[i].contains(&b) {
                    return Err(SemError::new(
                        SemErrorKind::LifetimeEscape,
                        "RESULT: Result value already matched or moved",
                    )
                    .with_binding(b));
                }
            }
            for &b in node.defs.iter().chain(node.creates_result.iter()) {
                if res_in[i].contains(&b) && !node.handles_result.contains(&b) {
                    return Err(SemError::new(
                        SemErrorKind::LifetimeEscape,
                        "RESULT: unhandled Result overwritten or lost before match",
                    )
                    .with_binding(b));
                }
            }
            if node.is_normal_exit {
                let mut cur = res_in[i].clone();
                for &b in &node.handles_result {
                    cur.remove(&b);
                }
                for &b in &node.creates_result {
                    cur.insert(b);
                }
                if let Some(&b) = cur.iter().next() {
                    return Err(SemError::new(
                        SemErrorKind::LifetimeEscape,
                        "RESULT: unhandled Result value at exit",
                    )
                    .with_binding(b));
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(succs: Vec<usize>) -> BorrowCfgNode {
        BorrowCfgNode {
            succs,
            ..BorrowCfgNode::default()
        }
    }

    #[test]
    fn nll_owner_write_before_and_after_last_use() {
        // Reject: x=0; p=&mut x; x=9; use(p); return x
        let mut n0 = node(vec![1]);
        n0.defs.push(0);
        let mut n1 = node(vec![2]);
        n1.defs.push(1);
        n1.creates_loan = Some(Loan {
            holder: 1,
            root: 0,
            is_mut: true,
        });
        let mut n2 = node(vec![3]);
        n2.defs.push(0);
        n2.owner_writes.push(0);
        let mut n3 = node(vec![4]);
        n3.uses.push(1);
        let mut n4 = node(vec![]);
        n4.uses.push(0);
        n4.owner_reads.push(0);
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2, n3, n4],
            param_ids: vec![],
        };
        assert_eq!(check_borrow_cfg(&cfg).unwrap_err().kind, SemErrorKind::AliasConflict);

        // Allow: x=0; p=&mut x; use(p); x=42; return x
        let cfg_ok = BorrowCfg {
            entry: Some(0),
            nodes: vec![
                node(vec![1]),
                BorrowCfgNode {
                    succs: vec![2],
                    defs: vec![1],
                    creates_loan: Some(Loan {
                        holder: 1,
                        root: 0,
                        is_mut: true,
                    }),
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![3],
                    uses: vec![1],
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![4],
                    defs: vec![0],
                    owner_writes: vec![0],
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![],
                    uses: vec![0],
                    owner_reads: vec![0],
                    ..BorrowCfgNode::default()
                },
            ],
            param_ids: vec![],
        };
        assert!(check_borrow_cfg(&cfg_ok).is_ok());
    }

    #[test]
    fn loop_backedge_keeps_loan_alive() {
        // 0: p = &mut x -> 1 (hdr)
        // 1 (hdr): -> 2 (body), 4 (exit)
        // 2: use(p) -> 3
        // 3: x = 0 -> 1 (backedge!)
        // 4: return x
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![
                BorrowCfgNode {
                    succs: vec![1],
                    defs: vec![1],
                    creates_loan: Some(Loan {
                        holder: 1,
                        root: 0,
                        is_mut: true,
                    }),
                    ..BorrowCfgNode::default()
                },
                node(vec![2, 4]),
                BorrowCfgNode {
                    succs: vec![3],
                    uses: vec![1],
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![1],
                    defs: vec![0],
                    owner_writes: vec![0],
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![],
                    uses: vec![0],
                    owner_reads: vec![0],
                    ..BorrowCfgNode::default()
                },
            ],
            param_ids: vec![],
        };
        assert_eq!(check_borrow_cfg(&cfg).unwrap_err().kind, SemErrorKind::AliasConflict);
    }

    #[test]
    fn exclusive_copy_conflict_vs_transfer() {
        // Reject when src remains live after copy.
        let cfg_conflict = BorrowCfg {
            entry: Some(0),
            nodes: vec![
                BorrowCfgNode {
                    succs: vec![1],
                    defs: vec![1],
                    creates_loan: Some(Loan {
                        holder: 1,
                        root: 0,
                        is_mut: true,
                    }),
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![2],
                    defs: vec![2],
                    uses: vec![1],
                    copy_loan: Some(LoanCopy {
                        dst: 2,
                        src: 1,
                        dst_is_mut: true,
                    }),
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![],
                    uses: vec![1, 2],
                    ..BorrowCfgNode::default()
                },
            ],
            param_ids: vec![],
        };
        assert_eq!(
            check_borrow_cfg(&cfg_conflict).unwrap_err().kind,
            SemErrorKind::AliasConflict
        );

        // Allow when src is dead after copy (transfer).
        let cfg_transfer = BorrowCfg {
            entry: Some(0),
            nodes: vec![
                BorrowCfgNode {
                    succs: vec![1],
                    defs: vec![1],
                    creates_loan: Some(Loan {
                        holder: 1,
                        root: 0,
                        is_mut: true,
                    }),
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![2],
                    defs: vec![2],
                    uses: vec![1],
                    copy_loan: Some(LoanCopy {
                        dst: 2,
                        src: 1,
                        dst_is_mut: true,
                    }),
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![],
                    uses: vec![2],
                    ..BorrowCfgNode::default()
                },
            ],
            param_ids: vec![],
        };
        assert!(check_borrow_cfg(&cfg_transfer).is_ok());
    }

    #[test]
    fn simultaneous_call_arg_holder_and_temp_conflict() {
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![
                BorrowCfgNode {
                    succs: vec![1],
                    defs: vec![1],
                    creates_loan: Some(Loan {
                        holder: 1,
                        root: 0,
                        is_mut: true,
                    }),
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![],
                    uses: vec![1],
                    call_arg_groups: vec![vec![
                        CallArgLoan::Holder {
                            holder: 1,
                            is_mut: true,
                        },
                        CallArgLoan::Temp {
                            root: 0,
                            is_mut: false,
                        },
                    ]],
                    ..BorrowCfgNode::default()
                },
            ],
            param_ids: vec![],
        };
        assert_eq!(check_borrow_cfg(&cfg).unwrap_err().kind, SemErrorKind::AliasConflict);
    }

    #[test]
    fn dead_code_after_return_ignored() {
        // 0: p = &mut x -> 1 (return)
        // 2 (unreachable): x = 0 -> 3 (use p)
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![
                BorrowCfgNode {
                    succs: vec![1],
                    defs: vec![1],
                    creates_loan: Some(Loan {
                        holder: 1,
                        root: 0,
                        is_mut: true,
                    }),
                    ..BorrowCfgNode::default()
                },
                node(vec![]),
                BorrowCfgNode {
                    succs: vec![3],
                    defs: vec![0],
                    owner_writes: vec![0],
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![],
                    uses: vec![1],
                    ..BorrowCfgNode::default()
                },
            ],
            param_ids: vec![],
        };
        assert!(check_borrow_cfg(&cfg).is_ok());
    }

    #[test]
    fn local_escape_rejected_param_escape_allowed() {
        let cfg_local = BorrowCfg {
            entry: Some(0),
            nodes: vec![
                BorrowCfgNode {
                    succs: vec![1],
                    defs: vec![1],
                    creates_loan: Some(Loan {
                        holder: 1,
                        root: 0,
                        is_mut: true,
                    }),
                    ..BorrowCfgNode::default()
                },
                BorrowCfgNode {
                    succs: vec![],
                    uses: vec![1],
                    escapes: vec![EscapeRef::Holder(1)],
                    ..BorrowCfgNode::default()
                },
            ],
            param_ids: vec![],
        };
        assert_eq!(
            check_borrow_cfg(&cfg_local).unwrap_err().kind,
            SemErrorKind::LifetimeEscape
        );

        let cfg_param = BorrowCfg {
            entry: Some(0),
            nodes: vec![BorrowCfgNode {
                succs: vec![],
                escapes: vec![EscapeRef::TempLocal(0)],
                ..BorrowCfgNode::default()
            }],
            param_ids: vec![0],
        };
        assert!(check_borrow_cfg(&cfg_param).is_ok());
    }

    #[test]
    fn v05_linear_owner_double_consume_rejected() {
        let mut n0 = node(vec![1]);
        n0.creates_owner = Some(1);
        let mut n1 = node(vec![2]);
        n1.consumes_owner.push(1);
        let mut n2 = node(vec![3]);
        n2.consumes_owner.push(1);
        let mut n3 = node(vec![]);
        n3.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2, n3],
            param_ids: vec![],
        };
        let err = check_borrow_cfg(&cfg).unwrap_err();
        assert!(err.msg.contains("CONSUMED"), "got: {}", err.msg);
    }

    #[test]
    fn v05_linear_owner_leak_on_exit_rejected() {
        let mut n0 = node(vec![1]);
        n0.creates_owner = Some(1);
        let mut n1 = node(vec![]);
        n1.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1],
            param_ids: vec![],
        };
        let err = check_borrow_cfg(&cfg).unwrap_err();
        assert!(err.msg.contains("LEAK"), "got: {}", err.msg);
    }

    #[test]
    fn v05_linear_owner_use_after_free_slice_rejected() {
        let mut n0 = node(vec![1]);
        n0.creates_owner = Some(1);
        let mut n1 = node(vec![2]);
        n1.defs.push(2);
        n1.creates_loan = Some(Loan {
            holder: 2,
            root: 1,
            is_mut: true,
        });
        let mut n2 = node(vec![3]);
        n2.consumes_owner.push(1);
        let mut n3 = node(vec![]);
        n3.uses.push(2);
        n3.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2, n3],
            param_ids: vec![],
        };
        let err = check_borrow_cfg(&cfg).unwrap_err();
        assert!(err.msg.contains("LIFETIME"), "got: {}", err.msg);
    }

    #[test]
    fn v05_linear_owner_borrow_use_before_free_ok() {
        let mut n0 = node(vec![1]);
        n0.creates_owner = Some(1);
        let mut n1 = node(vec![2]);
        n1.defs.push(2);
        n1.creates_loan = Some(Loan {
            holder: 2,
            root: 1,
            is_mut: true,
        });
        let mut n2 = node(vec![3]);
        n2.uses.push(2);
        let mut n3 = node(vec![4]);
        n3.consumes_owner.push(1);
        let mut n4 = node(vec![]);
        n4.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2, n3, n4],
            param_ids: vec![],
        };
        assert!(check_borrow_cfg(&cfg).is_ok());
    }

    #[test]
    fn v05_result_unused_rejected() {
        let mut n0 = node(vec![1]);
        n0.defs.push(1);
        n0.creates_result.push(1);
        let mut n1 = node(vec![]);
        n1.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1],
            param_ids: vec![],
        };
        let err = check_borrow_cfg(&cfg).unwrap_err();
        assert!(err.msg.contains("RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn v05_result_branch_only_rejected() {
        let mut n0 = node(vec![1, 2]);
        n0.defs.push(1);
        n0.creates_result.push(1);
        let mut n1 = node(vec![3]);
        n1.handles_result.push(1);
        let n2 = node(vec![3]);
        let mut n3 = node(vec![]);
        n3.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2, n3],
            param_ids: vec![],
        };
        let err = check_borrow_cfg(&cfg).unwrap_err();
        assert!(err.msg.contains("RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn v05_result_both_branches_ok() {
        let mut n0 = node(vec![1, 2]);
        n0.defs.push(1);
        n0.creates_result.push(1);
        let mut n1 = node(vec![3]);
        n1.handles_result.push(1);
        let mut n2 = node(vec![3]);
        n2.handles_result.push(1);
        let mut n3 = node(vec![]);
        n3.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2, n3],
            param_ids: vec![],
        };
        assert!(check_borrow_cfg(&cfg).is_ok());
    }

    #[test]
    fn v05_result_overwrite_pending_rejected() {
        let mut n0 = node(vec![1]);
        n0.defs.push(1);
        n0.creates_result.push(1);
        let mut n1 = node(vec![2]);
        n1.defs.push(1);
        n1.creates_result.push(1);
        let mut n2 = node(vec![]);
        n2.handles_result.push(1);
        n2.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2],
            param_ids: vec![],
        };
        let err = check_borrow_cfg(&cfg).unwrap_err();
        assert!(err.msg.contains("RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn v05_result_loop_recreation_rejected() {
        let n0 = node(vec![1]);
        let n1 = node(vec![2, 3]);
        let mut n2 = node(vec![1]);
        n2.defs.push(1);
        n2.creates_result.push(1);
        let mut n3 = node(vec![]);
        n3.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2, n3],
            param_ids: vec![],
        };
        let err = check_borrow_cfg(&cfg).unwrap_err();
        assert!(err.msg.contains("RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn v05_result_move_transfer_ok() {
        let mut n0 = node(vec![1]);
        n0.defs.push(1);
        n0.creates_result.push(1);
        let mut n1 = node(vec![2]);
        n1.handles_result.push(1);
        n1.defs.push(2);
        n1.creates_result.push(2);
        let mut n2 = node(vec![3]);
        n2.handles_result.push(2);
        let mut n3 = node(vec![]);
        n3.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2, n3],
            param_ids: vec![],
        };
        assert!(check_borrow_cfg(&cfg).is_ok());
    }

    #[test]
    fn v05_result_double_match_rejected() {
        let mut n0 = node(vec![1]);
        n0.defs.push(1);
        n0.creates_result.push(1);
        let mut n1 = node(vec![2]);
        n1.handles_result.push(1);
        let mut n2 = node(vec![3]);
        n2.handles_result.push(1);
        let mut n3 = node(vec![]);
        n3.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2, n3],
            param_ids: vec![],
        };
        let err = check_borrow_cfg(&cfg).unwrap_err();
        assert!(err.msg.contains("RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn v05_result_unreachable_ignored() {
        let mut n0 = node(vec![]);
        n0.is_normal_exit = true;
        let mut n1 = node(vec![2]);
        n1.defs.push(1);
        n1.creates_result.push(1);
        let mut n2 = node(vec![]);
        n2.is_normal_exit = true;
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: vec![n0, n1, n2],
            param_ids: vec![],
        };
        assert!(check_borrow_cfg(&cfg).is_ok());
    }
}

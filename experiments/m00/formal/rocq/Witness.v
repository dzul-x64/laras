(* M00 comparative witness: the frozen u8 contract in Rocq 9.
   This is an arithmetic witness only; it does not qualify an x86 model. *)

From Stdlib Require Import Arith.
From Stdlib Require Import PeanoNat.
From Stdlib Require Import Lia.

Definition U8 := { n : nat | n < 256 }.

Definition sum (a b : U8) : nat := proj1_sig a + proj1_sig b.

Definition checked (a b : U8) : option U8 :=
  match le_lt_dec 256 (sum a b) with
  | left _ => None
  | right hlt => Some (exist _ (sum a b) hlt)
  end.

Definition wrapping (a b : U8) : U8.
Proof.
  refine (exist _ (sum a b mod 256) _).
  apply Nat.mod_upper_bound.
  discriminate.
Defined.

Inductive Outcome : Type :=
  | Value : nat -> Outcome
  | Trap : Outcome.

(* Widened-integer oracle: explicit range comparison and remainder. *)
Definition oracle (a b : U8) : Outcome :=
  let s := sum a b in
  if Nat.ltb s 256 then Value s else Trap.

Definition oracle_wrapping (a b : U8) : nat :=
  let s := sum a b in s mod 256.

Theorem checked_value :
  forall (a b : U8), sum a b < 256 ->
    exists v, checked a b = Some v /\ proj1_sig v = sum a b.
Proof.
  intros a b h.
  unfold checked.
  destruct (le_lt_dec 256 (sum a b)) as [hle | hlt].
  - exfalso. lia.
  - exists (exist _ (sum a b) hlt). split; reflexivity.
Qed.

Theorem checked_trap :
  forall (a b : U8), 256 <= sum a b -> checked a b = None.
Proof.
  intros a b h.
  unfold checked.
  destruct (le_lt_dec 256 (sum a b)) as [hle | hlt].
  - reflexivity.
  - exfalso. lia.
Qed.

Theorem wrapping_is_remainder :
  forall (a b : U8),
    proj1_sig (wrapping a b) = sum a b mod 256.
Proof.
  intros a b. reflexivity.
Qed.

Theorem oracle_value :
  forall (a b : U8), sum a b < 256 -> oracle a b = Value (sum a b).
Proof.
  intros a b h. unfold oracle.
  rewrite (proj2 (Nat.ltb_lt _ _) h). reflexivity.
Qed.

Theorem oracle_trap :
  forall (a b : U8), 256 <= sum a b -> oracle a b = Trap.
Proof.
  intros a b h. unfold oracle.
  rewrite (proj2 (Nat.ltb_ge _ _) h). reflexivity.
Qed.

Print Assumptions checked_value.
Print Assumptions checked_trap.
Print Assumptions wrapping_is_remainder.
Print Assumptions oracle_value.
Print Assumptions oracle_trap.

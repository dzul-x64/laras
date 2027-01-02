# Documentation for pinned inputs

These source bytes are part of bootstrap or compiler test evidence. Run the CLI from the repository root with the exact relative path. Each entry is keyed by source and declaration. Inline comments take precedence.

~~~text
.github/laras-v01/frozen/m14_m21/helium_corpus/negative/01_wrong_type_add.laras#wrong_type_add Reject adding signed and unsigned 64-bit operands without a common implicit type.
.github/laras-v01/frozen/m14_m21/helium_corpus/negative/02_non_bool_branch_cond.laras#non_bool_branch_cond Reject a byte as a branch predicate even when its value is zero or one.
.github/laras-v01/frozen/m14_m21/helium_corpus/negative/03_use_before_init.laras#use_before_init Reject returning a local that was declared without an initializer.
.github/laras-v01/frozen/m14_m21/helium_corpus/negative/04_branch_join_uninit.laras#branch_join_uninit The false branch reaches the return without assigning the local.
.github/laras-v01/frozen/m14_m21/helium_corpus/negative/05_invalid_branch_target.laras#invalid_branch_target Reject a jump whose label has no definition in this function.
.github/laras-v01/frozen/m14_m21/helium_corpus/negative/06_break_outside_loop.laras#break_outside_loop Reject a break with no enclosing loop to exit.
.github/laras-v01/frozen/m14_m21/helium_corpus/negative/07_unapproved_target_note.laras#valid_payload_for_policy_denial Keep the program valid so denial can be attributed to target policy.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras#checked_add_u8 Trap when the mathematical sum exceeds 255.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/02_arith_u8_wrapping.laras#wrap_add_u8 Discard carry beyond bit seven so 255 plus one yields zero.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/03_arith_full_width.laras#exit_132_val Return 132 as ordinary data to distinguish it from a trap status.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/03_arith_full_width.laras#add_u64 Exercise unsigned addition across the high bit of a full machine word.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/03_arith_full_width.laras#add_i64 Exercise signed addition with both negative and positive full-width operands.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/04_flags_signed_vs_unsigned.laras#checked_add_u8_unsigned Check carry on unsigned overflow even when the signed overflow flag is clear.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/04_flags_signed_vs_unsigned.laras#checked_add_i8 Check signed overflow at 127 plus one even without an unsigned carry.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/05_branches_and_flag_clobber.laras#flag_clobber_cmp Preserve the comparison across a wrapping addition that changes machine flags.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/05_branches_and_flag_clobber.laras#branch_arms Add ten on the true path and subtract ten on the false path.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/06_loop_sum_and_empty.laras#loop_break_continue Skip the third term and stop before adding the eighth.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/06_loop_sum_and_empty.laras#sum_range Accumulate both endpoints and return zero when the lower bound exceeds the upper.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/07_short_circuit_effects.laras#sc_or_skip_trap A true first operand must bypass the overflowing increment at 255.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/07_short_circuit_effects.laras#sc_and_skip_trap A false first operand must bypass the overflowing increment at 255.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/08_independence_expr_and_inputs.laras#alt_cf_max_early Use an early return to select the greater signed operand.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/08_independence_expr_and_inputs.laras#alt_cf_max Select the greater operand through alternative control flow.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/08_independence_expr_and_inputs.laras#renamed_add Keep the signed sum unchanged when the parameter names change.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/08_independence_expr_and_inputs.laras#expr_mul Use multiplication to distinguish this expression from the same inputs added.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/08_independence_expr_and_inputs.laras#expr_add Provide the sum as the reference for renaming and operator changes.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/09_heldout_seed_20261219.laras#heldout_20261219 Choose between tripling the wrapped byte sum plus 17 and adding nine to the widened sum.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/10_heldout_seed_9410567.laras#heldout_9410567 Start from the bias and select the contribution of each index by parity.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/11_abi_args_0_6_and_live.laras#live_across_call Keep a value live across a call that may overwrite caller-saved registers.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/11_abi_args_0_6_and_live.laras#six_arg Exercise all six integer argument registers under System V AMD64.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/11_abi_args_0_6_and_live.laras#zero_arg Return 42 without reading an argument register.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/12_abi_seven_arg_stack.laras#seven_arg Exercise the first stack argument after six System V integer registers.
.github/laras-v01/frozen/m14_m21/helium_corpus/positive/13_high_reg_pressure.laras#high_pressure Keep multiple values live to exercise allocation under the no-spill constraint.
.github/laras-v01/frozen/m21/helium_holdout/01_u64_sub_mul_expr.laras#compute_u64 Multiply the unsigned difference before combining it with a separate bias.
.github/laras-v01/frozen/m21/helium_holdout/02_loop_with_branch.laras#weighted_step Double indices below the threshold and add five to each remaining index.
.github/laras-v01/frozen/m21/helium_holdout/03_u8_checked_overflow.laras#checked_sub_add_u8 Check subtraction before adding the third byte so an intermediate underflow remains visible.
bootstrap/E1/src/app/main.laras#main Read source on standard input and produce a static Linux x86-64 executable.
compiler/sysroot/linux/linux.laras#syscall_raw Return the raw syscall word so the caller can interpret Linux error encoding.
compiler/sysroot/linux/linux.laras#buf_addr Expose the start of mutable storage for an operation that receives length separately.
compiler/sysroot/linux/linux.laras#host_op Place three operands in the leading syscall positions and zero the unused positions.
compiler/sysroot/linux/linux.laras#free Unmap the owner using the original base address and allocation length.
compiler/sysroot/linux/linux.laras#bytes View the full mapping as writable bytes only while the heap owner is live.
compiler/sysroot/linux/linux.laras#alloc Map private writable memory, returning EINVAL for zero bytes and ENOMEM above the mapping limit.
compiler/sysroot/linux/linux.laras#close Release the owned file and convert a negative kernel result to a positive error number.
compiler/sysroot/linux/linux.laras#run_cmd Submit exactly one NUL-terminated shell command through virtual syscall 400.
compiler/sysroot/linux/linux.laras#run_checked Require at least 64 bytes of expected file metadata and execute only the descriptor that passed comparison.
compiler/sysroot/linux/linux.laras#run Use scratch space after the path for child startup and return the exit code or 128 plus the signal.
compiler/sysroot/linux/linux.laras#argc Bound argument indices by the count obtained from the process entry ABI.
compiler/sysroot/linux/linux.laras#symlink_at Create the link at linkpath with target as its stored contents.
compiler/sysroot/linux/linux.laras#make_dir_path Copy up to 255 non-NUL path bytes before calling mkdir relative to the working directory.
compiler/sysroot/linux/linux.laras#make_dir Require a final NUL and no earlier NUL within the 2 to 4096 byte path slice.
compiler/sysroot/linux/linux.laras#rename_exchange Exchange source and destination names without a temporary pathname.
compiler/sysroot/linux/linux.laras#rename_noreplace Reject a conflicting destination instead of replacing its directory entry.
compiler/sysroot/linux/linux.laras#rename_checked Use ordinary replacement semantics after checking both rename operands.
compiler/sysroot/linux/linux.laras#euid Read the process credential used for effective user permission checks.
compiler/sysroot/linux/linux.laras#chmod_exec Apply octal mode 0755 through the borrowed read handle.
compiler/sysroot/linux/linux.laras#stat_path Set follow to zero to inspect a symbolic link instead of its target.
compiler/sysroot/linux/linux.laras#stat_handle Convert descriptor metadata into the compact representation used by checked execution.
compiler/sysroot/linux/linux.laras#unlink_at Remove one path after validating its length and adding a terminator.
compiler/sysroot/linux/linux.laras#rename_at Use the shared rename operation with no exchange or no-replacement flag.
compiler/sysroot/linux/linux.laras#create_out Select executable permissions only for a flag value of one.
compiler/sysroot/linux/linux.laras#create_file Create a regular output with requested permissions 0644 and return ownership of its writer.
compiler/sysroot/linux/linux.laras#create_exec Create a program output with requested permissions 0755 and return its writer.
compiler/sysroot/linux/linux.laras#create_new Resolve a single name under sandbox descriptor 3 with private creation permissions.
compiler/sysroot/linux/linux.laras#len Measure the borrowed range in bytes without searching for a terminator.
compiler/sysroot/linux/linux.laras#open_path Permit path separators and resolve relative names from the process working directory.
compiler/sysroot/linux/linux.laras#open_read Restrict the read to a single name relative to sandbox descriptor 3.
compiler/sysroot/linux/linux.laras#write_all Report the total sent after all partial writes have completed.
compiler/sysroot/linux/linux.laras#read An empty destination succeeds immediately without attempting a kernel read.
compiler/sysroot/linux/linux.laras#arg Exclude the terminating NUL from the borrowed argument and report ENOENT for an invalid index.
compiler/sysroot/linux/linux.laras#stderr Use the diagnostic stream for messages that must stay separate from program output.
compiler/sysroot/linux/linux.laras#stdout Use the process output stream without creating a new owned file.
compiler/sysroot/linux/linux.laras#stdin Read from the inherited process input without opening a filesystem path.
tests/m01/helium_fixtures/positive/01_decls_and_consts.laras#noop Exercise an explicit return without a value from a void function.
tests/m01/helium_fixtures/positive/01_decls_and_consts.laras#compute Cast the unsigned count before assigning it to a signed local.
tests/m01/helium_fixtures/positive/03_control_flow.laras#loop_control Exercise loop exits and skipped iterations in the same body.
tests/m01/helium_fixtures/positive/03_control_flow.laras#classify Distinguish two negative arguments from a negative first argument alone.
tests/m01/helium_fixtures/positive/04_labels_and_jumps.laras#label_and_decl Join the two jumps with 7 or 42 and add the widened second local.
tests/m01/helium_fixtures/positive/05_operators_and_precedence.laras#compound_assign Parse updates that read and write the same binding.
tests/m01/helium_fixtures/positive/05_operators_and_precedence.laras#precedence Bind multiplication, division and remainder more tightly than addition and subtraction.
tests/m01/helium_fixtures/positive/06_literals.laras#literals Parse digit separators and base prefixes across several integer widths.
tests/m01/helium_fixtures/positive/07_qualified_calls.laras#calls_demo Resolve a qualified wrapping operation alongside a local helper call.
tests/m02/helium_fixtures/negative/01_shadowing.laras#bad_shadow Reject redeclaring an outer name inside a nested branch.
tests/m02/helium_fixtures/negative/02_uninit_read.laras#uninit_read A declaration alone cannot provide the value returned by this function.
tests/m02/helium_fixtures/negative/03_loop_join_uninit.laras#loop_join_uninit The loop can execute zero times and leave the result uninitialized.
tests/m02/helium_fixtures/negative/04_branch_join_uninit.laras#branch_join_uninit The local has a value only when the condition is true.
tests/m02/helium_fixtures/negative/05_jump_over_init.laras#jump_over_init A jump bypasses the only assignment before the return.
tests/m02/helium_fixtures/negative/06_immut_reassign.laras#immut_reassign Reject a second assignment to a binding declared without mut.
tests/m02/helium_fixtures/negative/07_i64_u64_mismatch.laras#i64_u64_mismatch Neither 64-bit operand can represent the full range of the other.
tests/m02/helium_fixtures/negative/08_non_bool_cond.laras#non_bool_cond Reject treating a 32-bit unsigned integer as a Boolean.
tests/m02/helium_fixtures/negative/09_lit_out_of_range.laras#lit_out_of_range Reject 256 at the first value beyond the unsigned byte range.
tests/m02/helium_fixtures/negative/10_break_outside_loop.laras#break_outside_loop A function body alone supplies no target for break.
tests/m02/helium_fixtures/negative/11_pub_missing_ret.laras#pub_missing_ret Require a public return annotation even when the returned expression is typed.
tests/m02/helium_fixtures/negative/12_void_binding.laras#void_binding Reject storage for a type that represents no value.
tests/m02/helium_fixtures/positive/01_checked_and_wrapping.laras#wrap_mul_u8 Keep the low eight bits of the product on overflow.
tests/m02/helium_fixtures/positive/01_checked_and_wrapping.laras#wrap_sub_u8 Wrap zero minus one to 255 instead of trapping.
tests/m02/helium_fixtures/positive/01_checked_and_wrapping.laras#wrap_add_u8 Reduce the sum modulo 256 even when carry is set.
tests/m02/helium_fixtures/positive/01_checked_and_wrapping.laras#checked_add_u8 Require a trap if a byte sum needs a ninth bit.
tests/m02/helium_fixtures/positive/02_widening_and_casts.laras#cast_to_u8 Check explicit narrowing from a signed 64-bit input to a byte.
tests/m02/helium_fixtures/positive/02_widening_and_casts.laras#widen_u32_i32 Promote both 32-bit operands to signed 64-bit arithmetic to cover both ranges.
tests/m02/helium_fixtures/positive/02_widening_and_casts.laras#widen_u8_i16 Promote the byte to a signed 16-bit value without losing its high bit.
tests/m02/helium_fixtures/positive/02_widening_and_casts.laras#widen_u8_u32 Extend the byte before adding it to a 32-bit unsigned operand.
tests/m02/helium_fixtures/positive/03_div_rem_extremes.laras#remainder_i8 Exercise signed remainder at the minimum byte value and negative divisors.
tests/m02/helium_fixtures/positive/03_div_rem_extremes.laras#div_i8 Exercise the unrepresentable signed quotient of -128 divided by -1.
tests/m02/helium_fixtures/positive/04_shifts.laras#shr_i8 Preserve the sign bit when shifting a negative byte toward the right.
tests/m02/helium_fixtures/positive/04_shifts.laras#shr_u8 Fill vacated high bits with zeros for unsigned right shifts.
tests/m02/helium_fixtures/positive/04_shifts.laras#shl_u8 Use a signed shift count with an unsigned byte operand.
tests/m02/helium_fixtures/positive/05_short_circuit_and_order.laras#left_to_right_trap Evaluate division before the checked byte increment when both could trap.
tests/m02/helium_fixtures/positive/05_short_circuit_and_order.laras#sc_or A true flag prevents division even with a zero divisor.
tests/m02/helium_fixtures/positive/05_short_circuit_and_order.laras#sc_and A false flag prevents division even with a zero divisor.
tests/m02/helium_fixtures/positive/06_control_flow_and_loops.laras#sibling_scopes Allow independent local bindings in disjoint sibling blocks.
tests/m02/helium_fixtures/positive/06_control_flow_and_loops.laras#branch_init Assign a local on both incoming paths before reading it.
tests/m02/helium_fixtures/positive/06_control_flow_and_loops.laras#sum_to Include the upper bound when accumulating from zero.
tests/m02/helium_fixtures/positive/07_labels_and_valid_jump.laras#valid_jump Skip the assignment of seven when the true branch jumps with 42.
tests/m02/helium_fixtures/positive/08_contextual_inference.laras#call_helper Infer the private helper result at a typed call site.
tests/m02/helium_fixtures/positive/08_contextual_inference.laras#default_i64 Infer a signed 64-bit type for the unconstrained literal 42.
tests/m02/helium_fixtures/positive/08_contextual_inference.laras#context_demo Use the annotated byte type to interpret the boundary literal 255.
tests/m14_m21/helium_corpus/negative/01_wrong_type_add.laras#wrong_type_add A negative signed operand and an unsigned word have no common lossless 64-bit addition type.
tests/m14_m21/helium_corpus/negative/02_non_bool_branch_cond.laras#non_bool_branch_cond The condition must be Boolean even if the byte has the value one.
tests/m14_m21/helium_corpus/negative/03_use_before_init.laras#use_before_init No path assigns the local before the function reads it.
tests/m14_m21/helium_corpus/negative/04_branch_join_uninit.laras#branch_join_uninit A single conditional assignment cannot establish initialization at the join.
tests/m14_m21/helium_corpus/negative/05_invalid_branch_target.laras#invalid_branch_target The missing_label reference cannot be resolved by a return that follows it.
tests/m14_m21/helium_corpus/negative/06_break_outside_loop.laras#break_outside_loop A return after break does not supply the missing loop target.
tests/m14_m21/helium_corpus/negative/07_unapproved_target_note.laras#valid_payload_for_policy_denial Use valid byte addition to isolate rejection of deferred targets or unknown features.
tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras#checked_add_u8 Adding 255 and one must fail before producing a byte result.
tests/m14_m21/helium_corpus/positive/02_arith_u8_wrapping.laras#wrap_add_u8 Adding 255 and one wraps to zero with the explicit wrapping operator.
tests/m14_m21/helium_corpus/positive/03_arith_full_width.laras#exit_132_value Use an ordinary byte return of 132 as a control for abnormal termination.
tests/m14_m21/helium_corpus/positive/03_arith_full_width.laras#add_u64 Adding one to the largest signed word still fits the unsigned result.
tests/m14_m21/helium_corpus/positive/03_arith_full_width.laras#add_i64 Adding negative one to one must produce a signed zero.
tests/m14_m21/helium_corpus/positive/04_flags_signed_vs_unsigned.laras#checked_add_u8_unsigned Adding 127 and one fits in an unsigned byte even though signed addition would overflow.
tests/m14_m21/helium_corpus/positive/04_flags_signed_vs_unsigned.laras#checked_add_i8 The signed result of 127 plus one is outside the representable range.
tests/m14_m21/helium_corpus/positive/05_branches_and_flag_clobber.laras#flag_clobber_cmp Choose a bias of 100 or 200 using the comparison made before the wrapping sum.
tests/m14_m21/helium_corpus/positive/05_branches_and_flag_clobber.laras#branch_arms With input zero the two branches must yield positive and negative ten.
tests/m14_m21/helium_corpus/positive/06_loop_sum_and_empty.laras#loop_break_continue With a limit of eight the sum excludes both three and eight and yields 25.
tests/m14_m21/helium_corpus/positive/06_loop_sum_and_empty.laras#sum_range Reversing the endpoints produces an empty range with a zero total.
tests/m14_m21/helium_corpus/positive/07_short_circuit_effects.laras#sc_or_skip_trap For a true flag and a byte of 255 the result is true without evaluating the addition.
tests/m14_m21/helium_corpus/positive/07_short_circuit_effects.laras#sc_and_skip_trap For a false flag and a byte of 255 the result is false without evaluating the addition.
tests/m14_m21/helium_corpus/positive/08_independence_expr_and_inputs.laras#alt_cf_max_early Return the first argument immediately when it exceeds the second.
tests/m14_m21/helium_corpus/positive/08_independence_expr_and_inputs.laras#alt_cf_max Select a value on each arm before reaching the shared return.
tests/m14_m21/helium_corpus/positive/08_independence_expr_and_inputs.laras#renamed_add Compare this temporary-bound sum with the direct expression under renamed inputs.
tests/m14_m21/helium_corpus/positive/08_independence_expr_and_inputs.laras#expr_mul For inputs two and three the result must be six rather than the sum five.
tests/m14_m21/helium_corpus/positive/08_independence_expr_and_inputs.laras#expr_add For inputs two and three the result must be five rather than the product six.
tests/m14_m21/helium_corpus/positive/09_heldout_seed_20261219.laras#heldout_20261219 Inputs 255 and one distinguish wrapping before widening from widening before addition.
tests/m14_m21/helium_corpus/positive/10_heldout_seed_9410567.laras#heldout_9410567 Add odd indices once and even indices twice to the initial bias.
tests/m14_m21/helium_corpus/positive/11_abi_args_0_6_and_live.laras#live_across_call Combine the first argument plus ten with twice the second argument plus one across a call.
tests/m14_m21/helium_corpus/positive/11_abi_args_0_6_and_live.laras#six_arg Combine three argument pairs so each of the six register positions affects the sum.
tests/m14_m21/helium_corpus/positive/11_abi_args_0_6_and_live.laras#zero_arg Provide the constant 42 as a baseline for calls without parameters.
tests/m14_m21/helium_corpus/positive/12_abi_seven_arg_stack.laras#seven_arg Include the seventh argument in the final pair of partial sums to expose a lost stack argument.
tests/m14_m21/helium_corpus/positive/13_high_reg_pressure.laras#high_pressure Reuse early partial sums after later computations to keep their inputs live.
tests/m21/helium_holdout/01_u64_sub_mul_expr.laras#compute_u64 Subtract the second operand plus three from the scaled difference.
tests/m21/helium_holdout/02_loop_with_branch.laras#weighted_step At the threshold the contribution changes from twice the index to the index plus five.
tests/m21/helium_holdout/03_u8_checked_overflow.laras#checked_sub_add_u8 For zero minus one plus one the first operation must fail before the final sum can restore zero.
compiler/crates/cli/tests/dx/generic/gold.laras#main Keep the nested generic identity calls intact so the inner 42 reaches the outer return.
compiler/crates/cli/tests/dx/generic/input.laras#main Test formatting when the return arrow touches the signature of a generic identity function.
compiler/crates/cli/tests/dx/nested/gold.laras#main Keep the nested Option type argument intact so the populated arm returns 42.
compiler/crates/cli/tests/dx/nested/input.laras#main Separate assignment punctuation from the closing generic bracket before matching the value.
compiler/crates/cli/tests/dx/rewrite/gold.laras#main Retain comments around the change from an absent value to a payload of 42.
compiler/crates/cli/tests/dx/rewrite/input.laras#main Exercise compact assignment with a trailing comment before an option match.
compiler/crates/cli/tests/dx/value/gold.laras#main Bind the payload from the populated union arm and preserve the empty fallback of 91.
compiler/crates/cli/tests/dx/value/input.laras#main Exercise constructor assignment without spaces before matching the union payload.
compiler/crates/cli/tests/dx08/branch/gold.laras#main Keep branch comments attached to their alternatives so the middle branch still returns 42.
compiler/crates/cli/tests/dx08/branch/input.laras#main Preserve both comment styles while expanding the compact three-way comparison.
compiler/crates/cli/tests/dx08/nested/gold.laras#main Retain the inner fallback independently of the outer conditional.
compiler/crates/cli/tests/dx08/nested/input.laras#main Exercise nested indentation with comments separating the two fallback paths.
compiler/crates/cli/tests/dx08/plain/gold.laras#main Keep the plain union match as the reference for the commented variant case.
compiler/crates/cli/tests/dx08/plain/input.laras#main Test unannotated union arms as the control for comment-preserving formatting.
compiler/crates/cli/tests/dx08/variant/gold.laras#main Retain the comments on both the payload variant and the empty variant.
compiler/crates/cli/tests/dx08/variant/input.laras#main Keep trailing variant comments separate from the next declaration while normalizing spacing.
~~~

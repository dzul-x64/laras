; M00 x86isa witness: run the actual checked-program bytes on the ACL2 x86isa
; model for four instructions (mov al, mov bl, add al bl, jb) and compare AL,
; CF and RIP with the frozen contract.
;
; This is a concrete model execution with checked expectations, not a
; universal theorem.  It exercises the real x86isa decoder and semantics.

(include-book "projects/x86isa/tools/execution/top" :dir :system :ttags :all)
(include-book "std/testing/assert-bang-stobj" :dir :system)

(in-package "X86ISA")

(defun checked-bytes (a b)
  (list #xB0 a #xB3 b #x00 #xD8 #x72 #x01 #xC3 #xCC))

(verify-guards checked-bytes)

(defun run-checked-case (a b x86)
  (declare (xargs :stobjs x86 :verify-guards nil))
  (b* ((prog (checked-bytes a b))
       (x86 (!app-view t x86))
       ((mv flg x86)
        (init-x86-state-64 nil 0 nil nil nil nil nil nil nil 2
                           (pairlis$ (create-canonical-address-list (len prog) 0) prog)
                           x86))
       ((when flg) (mv (list :init-failed a b) x86))
       (x86 (x86-run 4 x86))
       (al (n08 (rgfi *rax* x86)))
       (cf (flgi :cf x86))
       (rip (rip x86))
       (sum (+ a b))
       (expected-al (if (< sum 256) sum (- sum 256)))
       (expected-cf (if (< sum 256) 0 1))
       (expected-rip (if (< sum 256) 8 9))
       (ok (and (equal al expected-al)
                (equal cf expected-cf)
                (equal rip expected-rip))))
    (mv (if ok
            (list :ok a b al cf rip)
          (list :bad a b al cf rip expected-al expected-cf expected-rip))
        x86)))

(defun run-checked-cases (cases x86)
  (declare (xargs :stobjs x86 :verify-guards nil))
  (if (endp cases)
      (mv nil x86)
    (b* (((mv msg x86) (run-checked-case (caar cases) (cdar cases) x86))
         ((mv rest x86) (run-checked-cases (cdr cases) x86)))
      (mv (cons msg rest) x86))))

(defun all-ok-p (msgs)
  (if (endp msgs)
      t
    (and (eq (car (car msgs)) :ok)
         (all-ok-p (cdr msgs)))))

(defconst *checked-cases*
  '((200 . 55) (127 . 1) (255 . 1) (0 . 0) (250 . 10) (255 . 255)))

(acl2::assert!-stobj
 (b* (((mv results x86) (run-checked-cases *checked-cases* x86))
      (ok (all-ok-p results)))
   (prog2$ (cw "~%x86isa witness results: ~x0~%" results)
           (mv ok x86)))
 x86)

; M00 comparative witness: the frozen u8 contract in ACL2 8.7.
; This is an arithmetic witness only; it does not qualify an x86 model.
(in-package "ACL2")

(defun u8p (x)
  (and (natp x) (< x 256)))

(defun checked-sum (a b)
  (let ((s (+ a b)))
    (if (< s 256) s :trap)))

(defun wrapping-sum (a b)
  (mod (+ a b) 256))

(defthm checked-sum-exact
  (implies (and (u8p a) (u8p b) (< (+ a b) 256))
           (equal (checked-sum a b) (+ a b))))

(defthm checked-sum-traps
  (implies (and (u8p a) (u8p b) (<= 256 (+ a b)))
           (equal (checked-sum a b) :trap)))

(defthm wrapping-sum-commutes
  (equal (wrapping-sum a b) (wrapping-sum b a)))

(defthm checked-sum-255-1
  (equal (checked-sum 255 1) :trap))

(defthm wrapping-sum-255-1
  (equal (wrapping-sum 255 1) 0))

(defthm checked-sum-127-1
  (equal (checked-sum 127 1) 128))

(defthm wrapping-sum-remainder
  (implies (and (u8p a) (u8p b))
           (equal (wrapping-sum a b) (mod (+ a b) 256))))

(value-triple :m00-acl2-witness-ok)

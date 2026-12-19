/-
  M01 / PO-01: Formal 4-space indentation lexer for the frozen M01 subset.
-/
import Source.Syntax

namespace Source

inductive Token where
  | indent | dedent | newline | eof
  | ident (name : String)
  | intLit (val : Nat)
  | kw (name : String)
  | sym (s : String)
  deriving Repr, DecidableEq, Inhabited

inductive LexErrorKind where
  | lexIndent
  | lexLiteral
  | lexChar
  deriving Repr, DecidableEq, Inhabited

structure LexError where
  kind : LexErrorKind
  line : Nat
  msg : String
  deriving Repr, DecidableEq, Inhabited

def isBinDigit (c : Char) : Bool := c == '0' || c == '1'
def isOctDigit (c : Char) : Bool := '0' ≤ c && c ≤ '7'
def isHexDigit (c : Char) : Bool :=
  isAsciiDigit c || ('a' ≤ c && c ≤ 'f') || ('A' ≤ c && c ≤ 'F')

def hexVal (c : Char) : Nat :=
  if '0' ≤ c && c ≤ '9' then c.toNat - '0'.toNat
  else if 'a' ≤ c && c ≤ 'f' then 10 + (c.toNat - 'a'.toNat)
  else if 'A' ≤ c && c ≤ 'F' then 10 + (c.toNat - 'A'.toNat)
  else 0

def isDigitForBase (base : Nat) (c : Char) : Bool :=
  match base with
  | 2 => isBinDigit c
  | 8 => isOctDigit c
  | 16 => isHexDigit c
  | _ => isAsciiDigit c

/-- Parse digits with optional single `_` separators strictly between valid
digits. Trailing `_`, leading `_`, and double `__` are rejected. -/
def scanDigits (base : Nat) (line : Nat) (cs : List Char) :
    Except LexError (Nat × List Char) :=
  match cs with
  | [] => .error ⟨.lexLiteral, line, "empty integer literal"⟩
  | '_' :: _ => .error ⟨.lexLiteral, line, "leading underscore after prefix"⟩
  | c :: rest =>
    if !(isDigitForBase base c) then
      .error ⟨.lexLiteral, line, "invalid digit in integer literal"⟩
    else
      let rec go (acc : Nat) (prevUnder : Bool) : List Char → Except LexError (Nat × List Char)
        | [] =>
          if prevUnder then .error ⟨.lexLiteral, line, "trailing underscore in literal"⟩
          else .ok (acc, [])
        | '_' :: r =>
          if prevUnder then .error ⟨.lexLiteral, line, "consecutive underscores in literal"⟩
          else go acc true r
        | d :: r =>
          if isDigitForBase base d then
            go (acc * base + hexVal d) false r
          else if isIdentCont d then
            .error ⟨.lexLiteral, line, s!"invalid digit '{d}' for base {base}"⟩
          else if prevUnder then
            .error ⟨.lexLiteral, line, "trailing underscore in literal"⟩
          else
            .ok (acc, d :: r)
      go (hexVal c) false rest

/-- Lex an integer literal starting at `c :: rest` where `c` is an ASCII digit. -/
def lexNumber (line : Nat) (cs : List Char) : Except LexError (Nat × List Char) :=
  match cs with
  | '0' :: 'x' :: rest | '0' :: 'X' :: rest => scanDigits 16 line rest
  | '0' :: 'b' :: rest | '0' :: 'B' :: rest => scanDigits 2 line rest
  | '0' :: 'o' :: rest | '0' :: 'O' :: rest => scanDigits 8 line rest
  | _ => scanDigits 10 line cs

def takeWhile (p : Char → Bool) : List Char → List Char × List Char
  | [] => ([], [])
  | c :: rest =>
    if p c then
      let (xs, ys) := takeWhile p rest
      (c :: xs, ys)
    else ([], c :: rest)

/-- Skip horizontal spaces on a line body (reject tabs inside code too). -/
def skipSpaces (line : Nat) : List Char → Except LexError (List Char)
  | ' ' :: rest => skipSpaces line rest
  | '\t' :: _ => .error ⟨.lexIndent, line, "tab character not allowed"⟩
  | cs => .ok cs

/-- Lex all tokens on the body of a single non-blank, non-comment line. -/
def lexLineBody (line : Nat) (cs : List Char) : Except LexError (List Token) :=
  let rec go (fuel : Nat) (rem : List Char) (acc : List Token) : Except LexError (List Token) :=
    match fuel with
    | 0 => .error ⟨.lexChar, line, "line lexing limit exceeded"⟩
    | fuel + 1 =>
      match skipSpaces line rem with
      | .error e => .error e
      | .ok [] => .ok acc.reverse
      | .ok ('#' :: _) => .ok acc.reverse
      | .ok ('<' :: '<' :: '=' :: r) => go fuel r (.sym "<<=" :: acc)
      | .ok ('>' :: '>' :: '=' :: r) => go fuel r (.sym ">>=" :: acc)
      | .ok (':' :: '=' :: r) => go fuel r (.sym ":=" :: acc)
      | .ok ('-' :: '>' :: r) => go fuel r (.sym "->" :: acc)
      | .ok ('=' :: '=' :: r) => go fuel r (.sym "==" :: acc)
      | .ok ('!' :: '=' :: r) => go fuel r (.sym "!=" :: acc)
      | .ok ('<' :: '=' :: r) => go fuel r (.sym "<=" :: acc)
      | .ok ('>' :: '=' :: r) => go fuel r (.sym ">=" :: acc)
      | .ok ('<' :: '<' :: r) => go fuel r (.sym "<<" :: acc)
      | .ok ('>' :: '>' :: r) => go fuel r (.sym ">>" :: acc)
      | .ok ('+' :: '=' :: r) => go fuel r (.sym "+=" :: acc)
      | .ok ('-' :: '=' :: r) => go fuel r (.sym "-=" :: acc)
      | .ok ('*' :: '=' :: r) => go fuel r (.sym "*=" :: acc)
      | .ok ('/' :: '=' :: r) => go fuel r (.sym "/=" :: acc)
      | .ok ('%' :: '=' :: r) => go fuel r (.sym "%=" :: acc)
      | .ok ('&' :: '=' :: r) => go fuel r (.sym "&=" :: acc)
      | .ok ('|' :: '=' :: r) => go fuel r (.sym "|=" :: acc)
      | .ok ('^' :: '=' :: r) => go fuel r (.sym "^=" :: acc)
      | .ok (c :: r) =>
        if c ∈ ['+', '-', '*', '/', '%', '&', '|', '^', '~', '!', '=', '<', '>',
                '(', ')', ',', ':', '.', '{', '}'] then
          go fuel r (.sym (String.ofList [c]) :: acc)
        else if isAsciiDigit c then
          match lexNumber line (c :: r) with
          | .error e => .error e
          | .ok (val, r') => go fuel r' (.intLit val :: acc)
        else if isIdentStart c then
          let (idChars, r') := takeWhile isIdentCont (c :: r)
          let name := String.ofList idChars
          let tok := if isKeyword name then .kw name else .ident name
          go fuel r' (tok :: acc)
        else
          .error ⟨.lexChar, line, s!"unexpected character '{c}'"⟩
  go (cs.length + 1) cs []

/-- Pure structural line splitter (no opaque `String.splitOn` in kernel proofs). -/
def splitLinesAux (cur : List Char) : List Char → List (List Char)
  | [] => [cur.reverse]
  | '\n' :: rest => cur.reverse :: splitLinesAux [] rest
  | c :: rest => splitLinesAux (c :: cur) rest

def splitLines (src : String) : List (List Char) :=
  splitLinesAux [] src.toList

/-- Count leading spaces on a raw line, returning `none` for blank or
comment-only lines so they do not alter the indentation stack. -/
def measureIndent (lineNo : Nat) (raw : List Char) : Except LexError (Option (Nat × List Char)) :=
  let cs := raw.filter (· != '\r')
  let rec go (n : Nat) : List Char → Except LexError (Option (Nat × List Char))
    | [] => .ok none
    | '#' :: _ => .ok none
    | ' ' :: rest => go (n + 1) rest
    | '\t' :: _ => .error ⟨.lexIndent, lineNo, "tab indentation is forbidden"⟩
    | rest => .ok (some (n, rest))
  go 0 cs

/-- Emit `DEDENT` tokens until the top of the stack matches `col`. -/
def popToIndent (lineNo col : Nat) : List Nat → Except LexError (List Nat × List Token)
  | [] => .error ⟨.lexIndent, lineNo, "empty indent stack"⟩
  | top :: rest =>
    if top == col then .ok (top :: rest, [])
    else if top > col then
      match popToIndent lineNo col rest with
      | .error e => .error e
      | .ok (stk', toks) => .ok (stk', .dedent :: toks)
    else
      .error ⟨.lexIndent, lineNo, s!"invalid dedent to column {col}"⟩

/-- Lex a complete UTF-8 source string into an indentation-normalized token
stream ending with `EOF`. -/
def lex (src : String) : Except LexError (List Token) :=
  let lines := splitLines src
  let rec go (lineNo : Nat) (stack : List Nat) (acc : List Token) :
      List (List Char) → Except LexError (List Token)
    | [] =>
      let dedents := List.replicate (stack.length - 1) Token.dedent
      .ok (acc ++ dedents ++ [.eof])
    | raw :: rest =>
      match measureIndent lineNo raw with
      | .error e => .error e
      | .ok none => go (lineNo + 1) stack acc rest
      | .ok (some (col, body)) =>
        if col % 4 != 0 then
          .error ⟨.lexIndent, lineNo, s!"indentation column {col} is not a multiple of 4"⟩
        else
          let top := stack.headD 0
          let indentRes : Except LexError (List Nat × List Token) :=
            if col > top then .ok (col :: stack, [.indent])
            else if col == top then .ok (stack, [])
            else popToIndent lineNo col stack
          match indentRes with
          | .error e => .error e
          | .ok (stack', indToks) =>
            match lexLineBody lineNo body with
            | .error e => .error e
            | .ok lineToks =>
              go (lineNo + 1) stack' (acc ++ indToks ++ lineToks ++ [.newline]) rest
  go 1 [0] [] lines

end Source

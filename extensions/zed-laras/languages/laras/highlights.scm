; Dedicated Tree-sitter highlight queries for Laras (.laras)
; Styled after Zed's Rust/Zig highlight captures.
; General fallback MUST come first because Tree-sitter/Zed applies later captures with higher precedence.
(identifier) @variable

[
  "fn"
  "pub"
  "mut"
  "const"
  "return"
  "if"
  "else"
  "while"
  "match"
  "use"
  "requires"
  "ensures"
  "as"
  "and"
  "or"
  "not"
] @keyword

[
  "->"
  ":="
  "="
  "=="
  "!="
  "<"
  "<="
  ">"
  ">="
  "|"
  "^"
  "&"
  "<<"
  ">>"
  "+"
  "-"
  "*"
  "/"
  "%"
] @operator

[
  "("
  ")"
  "["
  "]"
] @punctuation.bracket

[
  ","
  ":"
  "."
  ";"
] @punctuation.delimiter

(boolean) @boolean
(comment) @comment
(string) @string
(integer) @number

(function_declaration
  name: (identifier) @function)

(call_expression
  function: (expression
    (identifier) @function.call))

(call_expression
  function: (expression
    (member_expression
      (identifier) @function.call)))

((identifier) @type
  (#match? @type "^[A-Z][A-Za-z0-9_]*$"))

((identifier) @constant
  (#match? @constant "^[A-Z][A-Z0-9_]+$"))

((identifier) @type.builtin
  (#match? @type.builtin "^(u64|u8|i64|i8|bool|string|List|Set|Map|Result|Option|slice)$"))

(const_declaration
  name: (identifier) @constant)

(const_declaration
  type: (type_expression) @type)

(binding_statement
  type: (type_expression) @type)

(cast_expression
  (type_expression) @type)

(generic_type
  name: (identifier) @type)

(parameter
  name: (identifier) @variable
  type: (type_expression) @type)

(function_declaration
  return_type: (type_expression) @type)

(use_declaration "use" @keyword)

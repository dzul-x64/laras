; Dedicated Tree-sitter highlight queries for Laras (.laras)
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
  "import"
  "requires"
  "ensures"
  "as"
  "and"
  "or"
  "not"
] @keyword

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
  name: (identifier) @variable.parameter
  type: (type_expression) @type)

(function_declaration
  return_type: (type_expression) @type)

(import_declaration
  module: (identifier) @module)

(identifier) @variable

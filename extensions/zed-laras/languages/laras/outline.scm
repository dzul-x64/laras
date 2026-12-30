(function_declaration
  "pub"? @context
  "fn" @context
  name: (identifier) @name) @item

(const_declaration
  "pub"? @context
  "const" @context
  name: (identifier) @name) @item

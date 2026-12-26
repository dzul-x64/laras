/**
 * Tree-sitter grammar for Laras (.laras)
 * Dedicated structural grammar for editor highlighting, navigation, and outline.
 * Semantic analysis remains exclusively in laras-lsp / E2.
 */
module.exports = grammar({
  name: "laras",

  extras: ($) => [/[ \t\r]+/, $.comment],

  word: ($) => $.identifier,

  rules: {
    source_file: ($) => repeat($._top_item),

    _top_item: ($) =>
      choice(
        $.import_declaration,
        $.function_declaration,
        $.const_declaration,
        $.statement,
        $._newline,
      ),

    _newline: (_) => /\n/,

    comment: (_) => token(seq("#", /[^\n]*/)),

    import_declaration: ($) =>
      seq("import", field("module", $.identifier)),

    function_declaration: ($) =>
      seq(
        optional("pub"),
        "fn",
        field("name", $.identifier),
        $.parameter_list,
        optional(seq("->", field("return_type", $.type_expression))),
        ":",
      ),

    const_declaration: ($) =>
      seq(
        optional("pub"),
        "const",
        field("name", $.identifier),
        optional(seq(":", field("type", $.type_expression))),
        "=",
        field("value", $.expression),
      ),

    parameter_list: ($) =>
      seq(
        "(",
        optional(seq($.parameter, repeat(seq(",", $.parameter)), optional(","))),
        ")",
      ),

    parameter: ($) =>
      seq(
        field("name", $.identifier),
        ":",
        field("type", $.type_expression),
      ),

    type_expression: ($) =>
      choice(
        $.generic_type,
        $.array_type,
        $.identifier,
      ),

    generic_type: ($) =>
      prec(
        2,
        seq(
          field("name", $.identifier),
          "<",
          optional("mut"),
          $.type_expression,
          repeat(seq(",", $.type_expression)),
          ">",
        ),
      ),

    array_type: ($) =>
      seq("[", $.type_expression, ";", $.integer, "]"),

    statement: ($) =>
      choice(
        $.binding_statement,
        $.return_statement,
        $.if_statement,
        $.else_statement,
        $.while_statement,
        $.match_statement,
        $.contract_statement,
        $.expression,
      ),

    binding_statement: ($) =>
      seq(
        optional("mut"),
        field("name", $.identifier),
        optional(seq(":", field("type", $.type_expression))),
        ":=",
        field("value", $.expression),
      ),

    return_statement: ($) =>
      prec.right(seq("return", optional($.expression))),

    if_statement: ($) => seq("if", $.expression, ":"),
    else_statement: ($) => seq("else", ":"),
    while_statement: ($) => seq("while", $.expression, ":"),
    match_statement: ($) => seq("match", $.expression, ":"),

    contract_statement: ($) =>
      seq(choice("requires", "ensures"), $.expression),

    expression: ($) =>
      choice(
        $.binary_expression,
        $.unary_expression,
        $.cast_expression,
        $.call_expression,
        $.index_expression,
        $.member_expression,
        $.parenthesized_expression,
        $.array_literal,
        $.identifier,
        $.integer,
        $.string,
        $.boolean,
      ),

    parenthesized_expression: ($) => seq("(", $.expression, ")"),

    array_literal: ($) =>
      seq(
        "[",
        optional(seq($.expression, repeat(seq(",", $.expression)), optional(","))),
        "]",
      ),

    call_expression: ($) =>
      prec(
        11,
        seq(
          field("function", $.expression),
          "(",
          optional(seq($.expression, repeat(seq(",", $.expression)), optional(","))),
          ")",
        ),
      ),

    index_expression: ($) =>
      prec(11, seq($.expression, "[", $.expression, "]")),

    member_expression: ($) =>
      prec(12, seq($.expression, ".", $.identifier)),

    cast_expression: ($) =>
      prec.left(10, seq($.expression, "as", $.type_expression)),

    unary_expression: ($) =>
      prec(9, seq(choice("not", "-"), $.expression)),

    binary_expression: ($) =>
      choice(
        prec.left(1, seq($.expression, "or", $.expression)),
        prec.left(2, seq($.expression, "and", $.expression)),
        prec.left(3, seq($.expression, choice("==", "!="), $.expression)),
        prec.left(4, seq($.expression, choice("<", "<=", ">", ">="), $.expression)),
        prec.left(5, seq($.expression, choice("|", "^", "&"), $.expression)),
        prec.left(6, seq($.expression, choice("<<", ">>"), $.expression)),
        prec.left(7, seq($.expression, choice("+", "-"), $.expression)),
        prec.left(8, seq($.expression, choice("*", "/", "%"), $.expression)),
        prec.right(0, seq($.expression, "=", $.expression)),
      ),

    boolean: (_) => choice("true", "false"),
    identifier: (_) => /[A-Za-z_][A-Za-z0-9_]*/,
    integer: (_) => /[0-9][0-9_]*/,
    string: (_) =>
      token(seq('"', repeat(choice(/[^"\\\n]/, seq("\\", /./))), '"')),
  },
});

# Bringing a small program to Laras

Start with the [score example](../cookbook/README.md). Keep its inputs and expected result fixed while translating it.

- From Python, keep the indentation and add explicit parameter and result types. Check integer ranges before relying on arithmetic.
- From Rust, recognize the iterator chain. Check the Laras ownership rules before assuming the same drop or borrow behavior.
- From Java or Dart, start with a top-level function. Identify who owns each dynamic buffer and when it is released.
- From C or C++, distinguish a process return value from a value printed to the terminal. Check overflow and conversion rules independently.

The snippets in the project introduction illustrate the author's preferences. They are not equivalent benchmark implementations.

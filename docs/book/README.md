# Your first program

If you have never installed Laras, [start with the Linux installation](../../README.md#first-time-here). No Laras compiler is needed for that path. Verify the installation with `laras --version`, then create a directory containing one file named `hello.laras`.

```laras
fn main() -> u64:
    println("Hello, World!")
    return 0
```

Run these commands from that directory on Linux x64.

```sh
laras run hello.laras
laras build hello.laras hello
./hello
```

The first and third commands each print `Hello, World!`. The program returns exit status 0. The indentation places both statements inside the function. The arrow gives the result type. Console output and the process exit status are separate observations.

Change the message, save, then run the file again. The previously built binary keeps the old message until you build again. For a diagnostic, replace the quoted string with an undeclared name and run `laras check hello.laras`. Restore the string before rebuilding.

If the command is missing, check [PATH setup](../../README.md#put-laras-on-path). Next, try [counting scores](../cookbook/README.md).

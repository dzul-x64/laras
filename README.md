# Laras

**Made for humans. Built for machines.**

Laras is a general-purpose programming language designed to be readable by humans and efficient for machines to execute. The name comes from the Indonesian word *laras*, meaning harmony or alignment. In this context, the alignment between humans and machines.

Laras is experimental. [Run your first program](docs/book/README.md) · [Read the reference](docs/reference/README.md) · [Explore the compiler](docs/internals/README.md)

## Why?

Well, I have a few problems with existing programming languages.

For instance, I don't particularly enjoy reading something like this.

```cpp
template <typename T>
std::enable_if_t<std::is_arithmetic_v<T>, T>
sum(const std::vector<T>& values) {
    return std::accumulate(values.begin(), values.end(), T{});
}
```

Or this.

```rust
fn sum<T>(values: &[T]) -> T
where
    T: Copy + std::iter::Sum<T>,
{
    values.iter().copied().sum()
}
```

And sometimes, I'm just too lazy to type all of this.

```java
public class Main {
    public static void main(String[] args) {
        System.out.println("Hello, World!");
    }
}
```

Fuck you, Java. I've hated this language ever since my university decided to use it for my Object-Oriented Programming course.

Anyway, I've spent quite some time exploring different programming languages, and I'm genuinely impressed by what people have managed to accomplish with them. What bothers me is how many seemingly unnecessary trade-offs I have to deal with just to enjoy their advantages.

I like Rust's approach to memory safety, but the amount of time and storage consumed during development is ridiculous. I like Go's simplicity, but it comes with a garbage collector, which, in my opinion, is the garbage itself. I like Dart's developer experience, but I'd rather have that experience without paying as much for its development runtime.

And before anyone tells me to buy a better laptop, I have a better idea. How about we make better software?

That's pretty much how Laras came into existence. I wanted a language that I could comfortably read, write, compile, and run on my own machine without constantly having to reconsider my hardware specifications.

## What does it look like?

```laras
fn main() -> u64:
    println("Hello, World!")
    return 0
```

This prints `Hello, World!` and exits with status 0.

Here's a slightly more practical example.

```laras
fn passed(score: u64) -> bool:
    return score >= 60

fn main() -> u64:
    mut scores: List<u64> := []

    scores.add(45)
    scores.add(80)
    scores.add(90)

    println(scores.iter().filter(passed).count())

    scores.free()
    return 0
```

The program prints `2`. Both 80 and 90 reach the cutoff. Change 45 to 60 and the count becomes `3`. The list owns its storage and the last call releases it. See the [cookbook](docs/cookbook/README.md) for the full walkthrough.

If you can figure out what the code does without having to learn Laras beforehand, then I'm heading in the right direction.

## Philosophy

I'm particularly interested in how much complexity we can eliminate from programming without sacrificing the capabilities that made things complex in the first place.

There's a difference between eliminating complexity and hiding it somewhere else. I'd prefer to do the former whenever possible. When complexity is unavoidable, at least make it explicit, understandable, and worth its existence.

A few things I care about:

- **Readability.** I shouldn't have to mentally transpile someone else's code into a language I understand.
- **Simplicity.** If we already have a perfectly reasonable way to do something, why introduce three more?
- **Correctness.** Let the compiler deal with mistakes it can identify instead of making me discover them at runtime.
- **Performance.** I paid for my hardware. I'd like to actually benefit from it.
- **Productivity.** Compilation time, memory consumption, disk writes, and tooling responsiveness are part of the developer experience.
- **Independence.** Installing an entire collection of unrelated development tools just to compile a program feels a little excessive.
- **Predictability.** I want to know when my program allocates memory, releases resources, performs expensive operations, or does something potentially stupid.

Also, no garbage collector. I'm quite serious about that one.

## Where did the ideas come from?

Laras takes inspiration from Python, C, Rust, Go, Dart, V, and several other programming languages that I honestly can't remember at the moment.

I don't think any particular language has figured everything out, including this one. I'm simply taking the ideas I find useful, reconsidering their trade-offs, and figuring out how well they work together.

## Getting started

On Linux x64, save the first Laras example above as `hello.laras` in an empty directory. With the CLI on your PATH, run the following commands.

```sh
laras check hello.laras
laras run hello.laras
laras build hello.laras hello
./hello
```

The check validates the source. The run command and the executable each print `Hello, World!`. Change the greeting and run the source again. The executable keeps its original greeting until you rebuild it.

If the shell cannot find `laras`, check `command -v laras`. To build from a checkout with a trusted native seed, follow the [Linux build guide](docs/internals/README.md). For editor setup, see [Zed and the language server](docs/EDITORS.md).

## What's the plan?

Laras is intended to be a self-hosted programming language with a coherent toolchain, a practical standard library, and minimal external dependencies. Native compilation is the primary focus, with C and WebAssembly as additional compilation targets.

I'm also interested in exploring a few ideas beyond the language itself.

| Project | What I'm trying to accomplish |
|---|---|
| PACE | Make memory management efficient without forcing everyone to become an allocator engineer. |
| GPMDI | Explore whether data structures can adapt to their actual usage without compromising data integrity. |
| CVN | Make mathematical expressions easier to understand through contextual and visual representations. |

Eventually, I'd like to use Laras to build web applications, databases, graphical interfaces, game engines, and whatever else I become unnecessarily curious about.

That being said, I'd like to finish the damn compiler first.

## Current status

Experimental. Things will break, APIs will change, and some of the ideas described above might turn out to be terrible once implemented.

I'd rather find that out through actual development than spend the next ten years arguing about programming language design.

| I want to… | Start here |
|---|---|
| Learn by changing a program | [Book](docs/book/README.md) and [cookbook](docs/cookbook/README.md) |
| Check what a construct means | [Language reference](docs/reference/README.md) |
| Check library coverage on Linux | [Module status and limits](docs/B08_FEATURE_STATUS.md) |
| Follow a program through the compiler | [Internals](docs/internals/README.md) |
| Understand a design choice | [Design notes](docs/design/README.md) |
| Try a familiar example in Laras | [Migration guide](docs/migration/README.md) |

## Contributing

If you have a better way to solve something, I'm interested. Just explain the problem, why the existing approach is insufficient, what your solution improves, and what it costs.

I'm particularly fond of contributions that make the project smaller while making it more capable.

Read [CONTRIBUTING.md](CONTRIBUTING.md) for the workflow and [the documentation style guide](docs/STYLE.md) for examples.

## License

See [LICENSE](LICENSE).

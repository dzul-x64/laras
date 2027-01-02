# Contributing to Laras

Start with a program you want to write. Show what happens today, what should happen, and why the difference matters. Include the compiler revision, host, target and the smallest useful input. Remove secrets and local paths.

## Making a change

1. Find the first layer that owns the behavior in the [implementation map](docs/internals/README.md). Change the shared rule once.
2. Run the real consumer. Compare its result with a prediction made before the change. Include a failure or boundary case. For diagnostics, record the offending span as well as the message.
3. Update public comments and the relevant [guide](docs/README.md). For navigation, edit [config.laras](tools/docs/config.laras) and [regenerate the index](tools/docs/README.md). Run every changed example with the built compiler. Keep generated output in a temporary directory.
4. Review the diff for unrelated movement, hidden dependencies, unnecessary allocations and repeated writes. State what you did not test.

For a new feature, include an existing program that benefits and the cost of maintaining the feature. A smaller patch that solves the same problem is welcome. See the [design decisions](docs/spec/Laras_Philosophy.md) and [API guidelines](docs/spec/Laras_API_Guidelines.md).

For security reports use the [private reporting policy](SECURITY.md).

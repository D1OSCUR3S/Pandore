# Contributing to Pandore

Pandore is early (0.x). The API and the addon ABI change without notice.

## Before you start

- Read [docs/DECISIONS.md](docs/DECISIONS.md). It is the source of truth. If
  your change contradicts it, open an issue first.
- Open an issue before a large change, so we agree on the direction.
- The rules in [CLAUDE.md](CLAUDE.md) apply to every contributor, human or
  agent.

## Clean-room policy

Never paste code from other notch apps, including
[vorssaint-utils](https://github.com/vorssaint/vorssaint-utils) (GPL-3.0-or-later).
Implement from Apple documentation and the notes in `docs/reference/`.

## Checks

From the repository root, before you open a pull request:

```bash
cargo test
```

From `addons/`:

```bash
cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings
```

Working on the Linux or Windows shell: start at
[shells/README.md](shells/README.md).

If you touch `shells/macos/`:

```bash
shells/macos/build.sh test
```

## Pull requests

- Target the `main` branch.
- One topic per pull request.
- Update the documents your change affects, in the same pull request.

## License

By contributing, you agree that your work is released under the
[MIT license](LICENSE).

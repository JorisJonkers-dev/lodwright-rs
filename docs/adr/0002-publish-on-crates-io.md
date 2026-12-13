---
status: accepted
date: 2026-12-13
---
# The library crates are published on crates.io

**Accepted.** The Toolbox and the other Components depend on lodwright-rs through a git submodule and a path. Publishing
the crates lets them depend on a version instead, which is the plan in the Toolbox issue 1101. Nothing is published by
the change that records this: there is no crates.io token yet, and the first publish is the owner's call.

## Which crates

The Toolbox consumes `lodwright-api`, `lodwright-contract`, `lodwright-core` and `lodwright-assets` (and
`lodwright-testkit` as a dev-dependency). Published are those, every crate of this workspace that they depend on, and
the command line, because people would `cargo install` it:

| Order | Package | Why |
| --- | --- | --- |
| 1 | `lodwright-assets` | consumed by the Toolbox; needed by `lodwright-gen` and `lodwright-api` |
| 2 | `lodwright-contract` | consumed; needed by `lodwright-gen`, `lodwright-api`, `lodwright-cli` |
| 3 | `lodwright-core` | consumed; needed by `lodwright-gen`, `lodwright-api`, `lodwright-cli` |
| 4 | `lodwright-dds` | needed by `lodwright-gen`, `lodwright-api` |
| 5 | `lodwright-nif` | needed by `lodwright-gen` |
| 6 | `lodwright-gen` | needed by `lodwright-api`, `lodwright-cli` |
| 7 | `lodwright-plugin-meta` | needed by `lodwright-api` |
| 8 | `lodwright-api` | consumed: the library entry point |
| 9 | `lodwright-cli` | the `lodwright` program (`cargo install lodwright-cli`) |

Not published, `publish = false`: `lodwright-testkit` (synthetic fixtures; only dev-dependencies name it, by path alone,
which cargo drops from a package), `xtask` and the fuzz workspace. The Toolbox's own tests that use the test kit keep
using the path.

All crate names were free on crates.io on 2026-12-13 and are already prefixed.

## Versions

One version for the whole workspace: release-please (`release-type: simple`) bumps `workspace.package.version`, and
every dependency between published crates in `[workspace.dependencies]` is `{ path = ..., version = ... }` on a line
annotated `x-release-please-version`, which the `generic` updater of release-please rewrites in the same release pull
request. `release.yml` then refreshes the lock entries as before. A caller should use one version of every
`lodwright-*` crate.

## What a package holds

`src/`, `build.rs` (`lodwright-api`), `Cargo.toml`, a short `README.md`, a copy of `LICENSE` (and `LICENSE-MPL-2.0` in
`lodwright-core` and `lodwright-gen`, which contain the MPL-2.0 files `trees.rs`). Tests, benchmarks, golden data,
schemas and docs stay in the repository: the tests need `lodwright-testkit`, which is not published. A package is
7 to 30 files, 44 to 495 KiB (16 to 134 KiB compressed); the nine together are about 1.9 MiB. No game data: the
repository has none (`cargo xtask guards`), and a package holds sources only. `task publish:consistency` fails when a
licence copy differs from the original or when `PACKAGES` in `release.yml` differs from the set of packages that are not
`publish = false`.

`lodwright-api`'s `build.rs` hashes the sources of the other crates into the build identity (`LODWRIGHT_BUILD`). Built
from crates.io those directories are not beside it, so the identity is the version plus the hash of nothing: it still
tells versions apart, and the sources of a version are fixed.

## Licence

GPL-3.0-only for every crate; `lodwright-core`, `lodwright-gen` and `lodwright-api` declare `GPL-3.0-only AND
MPL-2.0` because of the two translated files (docs/LICENSING.md). `deny.toml` checks the crates' own licences now that
they are not private. `esplugin` (GPL-3.0) is a dependency of `lodwright-plugin-meta`, which is GPL-3.0-only.

## How it is checked and released

- `task publish:dry-run` (in `task check` and the pipeline's Checks job) runs `cargo publish --workspace --dry-run
  --locked`. Since Cargo 1.90 that packages every publishable crate, resolves them against each other from a
  temporary local registry (so crates that are not on crates.io yet resolve) and builds each package, up to the upload.
- After the tag, the `crates-io` job of `release.yml` publishes the packages of `PACKAGES` in order, one `cargo publish
  --locked --package` each. A version already on crates.io is skipped, so a run can be repeated. A crate that needs a
  sibling published a moment ago is tried again (10 attempts, 30 seconds apart) while the index lacks it.
- Authentication: Trusted Publishing (OIDC) once a crate exists and has a configuration; the secret
  `CARGO_REGISTRY_TOKEN` for a crate that does not exist yet. The setup is written above the job.
- A published version can be yanked but never deleted, and a name is taken for good.

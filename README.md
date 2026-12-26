# Homepage for lemonfiber

**One page linking everything, with live status.**
Homepage is one of the parts the stack lemonfiber ships is built from.
Without it: Remember a dozen URLs and ports.

## How lemonfiber carries it

The default bundle in
[lemonfiber-plugins](https://github.com/lemonfiber/lemonfiber-plugins) pins this
repository by a revision and the digests of its manifest and its tree, and
lemonfiber compiles that tree in.
lemonfiber assembles Homepage into the stack it ships as a stack service.
Homepage's image is its own. The adapter that speaks lemonfiber's
`dashboard.show@1` contract in front of it is built from this repository, and its
image is published from every commit on `main` and from the release train's tag.
The manifest runs that adapter beside Homepage: it writes the groups and widgets
the core hands it into the files Homepage reads, in Homepage's configuration
directory, which it shares. The catalogue's pin moves by a reviewed pull request.

## What it asks outside the stack

Homepage's image holds a page built with no settings, which asks for the newest
Homepage. The adapter has Homepage build the page again from the files here within
seconds of its start, and `hideVersion` in `settings.yaml` leaves the question out of
that one. So Homepage's server asks `api.github.com` for the list of Homepage's releases
only when somebody opens the page before then, or once `hideVersion` is taken out, at
most once every five minutes. The request is a plain `GET` with the user agent
`homepage`; it carries nothing of the household or its services, and GitHub sees the
address it comes from. Where the answer names a newer release, the page says an update is
available.

## What is here

| Path | What it is |
| --- | --- |
| `plugin.toml` | The part's manifest |
| `Cargo.toml`, `src/` | The adapter, built on `lemonfiber-adapter-kit` |
| `Dockerfile` | The adapter's image |
| `config/homepage/` | The files Homepage starts with, written into its configuration directory |
| `recordings/homepage/` | The responses its proofs are proved against |
| `conformance/` | One recording per case of `dashboard.show@1`, answered by the adapter in front of the pinned Homepage |
| `targets.toml` | The lemonfiber its checks run against |
| `proofs.json` | What those checks said, committed |

## Checks

The plugin verdict is one job of spec's
[`first-party-plugin`](https://github.com/lemonfiber/spec/blob/main/.github/workflows/first-party-plugin.yml)
workflow: the manifest as the lemonfiber `targets.toml` names reads it, every
proof against its recording, every conformance recording, and every pinned
digest. `rust.yml` holds the
adapter to its format, lints, tests, every line covered and its dependency
policy. This repository holds no Python of its own. `just ci` runs the gates
that need nothing but this tree.

## Licence

The data in this repository is under the licence in `LICENSE`.
Homepage itself is under GPL-3.0-only and is not distributed here: this
repository names an image, it does not contain one.

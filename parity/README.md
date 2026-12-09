# Parity ledger schema

`PARITY_LEDGER.toml` is the definition of "Multiverse-Core parity" for this
crate: one `[[row]]` per `/mv` subcommand or domain area. Progress is the row
count, not a percentile produced by hand.

Validate and score it with:

```sh
python3 tools/parity_check.py
```

The checker also proves the paperwork: every test named by a `done` row must
exist as a `#[test]` function in `src/` or `tests/`. Rename a test without
updating the ledger and the check fails.

## Row kinds

| `kind` | What it is |
|---|---|
| `command` | one `/mv` subcommand, with aliases, usage and permission node |
| `domain` | a model, config, registry, engine, parsing or inventory area |

## Fields

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | stable, unique, kind-prefixed (`cmd.load`, `config.worlds_file`) |
| `kind` | yes | `command` or `domain` |
| `family` | yes | grouping used by the dashboard: `lifecycle`, `settings`, `inventory`, … |
| `upstream` | yes | the upstream command path or behaviour this row ports |
| `status` | yes | `done`, `partial`, `todo` or `out-of-scope` |
| `weight` | yes | `1` (nice to have) … `5` (a server cannot be run without it) |
| `semantics` | yes | the sub-behaviours that must exist before the row can be `done` |
| `tests` | yes | test identifiers; **required** when `status = "done"` |
| `notes` | yes | what the row means, including the upstream quirk or refusal |

Command rows also carry `aliases`, `usage` and `permission`.

## Status

| Status | Score | Meaning |
|---|---:|---|
| `done` | 1.0 | implemented and covered by at least one named test |
| `partial` | 0.5 | implemented but a documented sub-behaviour or test is missing |
| `todo` | 0 | not implemented |
| `out-of-scope` | 0 | a documented refusal; the row exists so nobody re-opens it by accident |

Weighted score = `Σ status_score × weight / Σ weight`.

## Editing rules

- Changing an id or weight is a coordinated change: the checker and the audit
  both key off them.
- A row is `done` only when its `tests` names a test that exists and fails when
  the implementation is removed.
- An `out-of-scope` row states why the behaviour is refused and what plays its
  role in Sunrise. It never carries tests.

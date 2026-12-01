# Future: Rust rewrite — reference notes

Saved for a possible future Rust rewrite of CMModernUI.

## Tool: rust-anything
- Repo: https://github.com/erkamyaman/rust-anything
- License: MIT OR Apache-2.0
- What it does: a CLI that ports code to Rust one function or unit at a time. It records how the
  original code behaves (return values, errors, printed output) and blocks the Rust version until
  it matches every recorded case. It can also port whole CLIs and servers.

### Quick start (from the project README)
```bash
cargo install rust-anything        # or: npm install -g rust-anything
rust-anything setup                # adds it to Claude Code / other agents
rust-anything doctor               # checks the runtimes the original code needs
rust-anything go -- <slow command> # profile, bridge, record, port, gate, switch on
```
Other commands: `analyze`, `record` (also `--from-tests`), `diff`, `gate`, `enable`/`disable`,
`app record`, `app front-door`, `app lift`, `app drift`. A GitHub Action is available for CI.

### Caveats to keep in mind
- Recording runs the original's real code, so work on a copy and use a test database.
- `--sandbox` needs bubblewrap on Linux (the README says that Linux path hasn't been run yet).
- Before relying on it, check which languages it supports and confirm CMModernUI's language is one of them.

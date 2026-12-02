# CLI reference

| Command | Status | Notes |
|---|---|---|
| `nvb new <name>` | works | creates `nvb.toml`, `src/Main.nvb`, `tests/MainTest.nvb`, `assets/` |
| `nvb init` | works | scaffolds in the current directory (never overwrites files) |
| `nvb run [file]` | works | default entry from `nvb.toml` `[build] entry` |
| `nvb build` | partial | full compile; writes `target/<name>.nvbs` listing. No standalone executable yet |
| `nvb test` | works | runs every `tests/**/*.nvb`; a test fails on any uncaught exception |
| `nvb check [file]` | works | parse + type check |
| `nvb fmt [--check] [files]` | works | re-indents; preserves spelling and comments |
| `nvb clean` | works | removes `target/` |
| `nvb version`, `nvb help` | works | |
| `nvb add/remove/update/package` | not implemented | exits with code 2 |

Exit codes: 0 success, 1 failure (compile error, uncaught exception, failed tests), 2 usage error / not implemented.

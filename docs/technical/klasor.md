# Repository structure and naming

Status — **Approved**

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Repository | Keep the core, interface and documentation in one repository. | Contract changes can be reviewed together. | Delegated |
| 2 | Core layout | Separate domain, application and infrastructure as Rust crates and group each by subsystem. | The compiler can reject dependencies in the wrong direction. | Delegated |
| 3 | Interface layout | Group interface code by feature and keep shared components separate. | Related files stay together. | Delegated |
| 4 | Import rules | Check interface imports automatically. | TypeScript folders alone do not enforce boundaries. | Delegated |
| 5 | Language | Write code, comments, commits and identifiers in English. | International contributors need one development language. | Delegated |
| 6 | Style | Follow standard Rust and TypeScript naming and automatic formatters. | Reviews should focus on behavior. | Delegated |
| 7 | Tests | Keep unit tests beside code and cross-system tests in the shared test directory. | Test scope is visible from its location. | Delegated |
| 8 | Generated files | Mark generated types and prohibit manual edits. | A later generation would erase them. | Delegated |

## Planned structure

```text
crates/
├── domain/           rules and entities
├── application/      use cases and contracts
├── infrastructure/   storage, providers and platform services
├── core/             process startup, composition and the local socket
├── client/           published contract and shared local connection
├── desktop/          Tauri shell
└── command/          terminal command and MCP bridge
ui/
├── app/              window composition and styles
├── features/         interface features
├── shared/           shared components and design roles
└── translations/     Turkish and English text
tests/                integration and end-to-end tests
experiments/          numbered technical trials
tools/                checks, measurements and release scripts
docs/                 project documentation
```

`crates/command/` holds the MCP bridge so far. It is a library, and `desk-core bridge` runs it, which keeps the package at two programs. Create each directory when its first real file is ready. `tools/check.py` enforces the dependency and import rules. Experiments and tools stay outside release packages.

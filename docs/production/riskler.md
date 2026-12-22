# Risk register

Status — **Updated continuously**

Review risks weekly and at every gate. Keep closed risks with the reason for closure.

| ID | Category | Risk | Likelihood | Impact | Response | Early sign | Status |
|---|---|---|---|---|---|---|---|
| R-001 | Production | The v1.0 scope is too large for one maintainer. | High | High | Deliver usable milestones and move features out before extending the schedule. | A milestone exceeds its pessimistic estimate. | Open |
| R-002 | Legal | A provider restricts third-party interfaces or automatic account changes. | Medium | High | Use official tools, disclose the risk and keep every provider optional. | Terms change or an account receives a warning. | Open |
| R-003 | Technical | A CLI update breaks its adapter. | High | High | Detect capabilities, test supported versions and retain terminal access. | Unknown events or failed compatibility tests appear. | Open |
| R-004 | Technical | WebKitGTK behaves differently across Linux systems. | Medium | High | Test early and preserve the option to change the shell. | A rendering defect cannot be fixed in application code. | Open |
| R-005 | Technical | Agent handoff repeats or loses work. | Medium | High | Use one controller, checkpoints and explicit uncertainty. | A trial cannot prove whether a command ran. | Open |
| R-006 | Technical | Visual Markdown editing changes untouched text. | Medium | High | Compare source before and after every prototype edit and keep source mode available. | A small edit creates unrelated changes. | Open, saving method proven in trial 02 and used in the vertical slice |
| R-007 | Security | An agent uses broad local access to bypass application rules. | Medium | High | State enforcement limits and use provider sandboxes where available. | A blocked action succeeds through the terminal. | Open |
| R-008 | Market | Existing workspaces cover the same needs first. | High | Medium | Prioritize documents, decisions and separate questions. | Alpha users see only another agent launcher. | Open |
| R-009 | Production | The maintainer cannot review unfamiliar Rust code. | Medium | Medium | Keep boundaries small, explain changes at system level and rely on automated checks. | A change cannot be explained or tested in isolation. | Open |
| R-010 | Technical | An update of WebKitGTK or the graphics libraries changes the environment settings that keep memory below the target. | Medium | Medium | Set them in one place and repeat the document measurement in every milestone. | An open document uses more memory or the window stays empty after a system update. | Open |

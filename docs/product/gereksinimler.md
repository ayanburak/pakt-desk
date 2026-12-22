# Performance and quality requirements

Status — **Draft**

## Principles

Apply [efficiency and order](vizyon.md) as measurable limits. The numbers are initial targets chosen before a technology was selected. The first working prototype must measure them, and any revision belongs in the [decision change log](../production/karar-kaydi.md).

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Reference machine | Measure on Linux with four CPU cores, 8 GB of memory and an SSD. | Targets met on modest hardware also hold on faster machines. | Delegated |
| 2 | Measurement boundary | Report the application's own processes separately from AI tools and user commands. | The application cannot control how much memory an external CLI uses. | Delegated |
| 3 | Targets | Use the performance targets below. | Vague goals cannot reveal a regression. | Delegated |
| 4 | Scale | Remain usable at the project sizes below. | Long-running AI work accumulates files and conversations. | Delegated |
| 5 | Technology test | Test technology candidates against these targets before choosing one. | Framework choice largely determines startup time, memory use and package size. | Delegated |
| 6 | Responsiveness | Keep the interface responsive during indexing, file reads and agent output. | Background work should not interrupt reading or typing. | Delegated |
| 7 | Long operations | Show progress and offer cancellation when an operation takes longer than one second. | Users need to know whether the application is working. | Delegated |
| 8 | Regressions | Investigate and explain any measured regression above 10 percent before release. | Small losses otherwise accumulate unnoticed. | Delegated |
| 9 | Draft safety | Lose at most five seconds of unsaved editing after a crash. | Frequent recovery points limit lost work without writing every keystroke. | Delegated |
| 10 | Write safety | Leave either the complete old file or the complete new file after an interrupted save. | A partial write can destroy user work. | Delegated |
| 11 | Failure isolation | Keep supported background tasks running if the interface crashes, subject to technical validation. | A display failure should not end hours of agent work. | Delegated |
| 12 | Context savings | Compare the same tasks with and without each context feature and publish only measured results. | Unverified savings claims would mislead users. | Delegated |

## Performance targets

Timings are 95th percentile values on the reference machine unless stated otherwise.

| Measure | Target |
|---|---|
| Cold start to a usable window | 2 seconds |
| Open a project with 10,000 files | 1 second to a usable file list |
| Switch between open tabs | 100 milliseconds |
| Show typed text | 50 milliseconds |
| Show first results from an existing index | 200 milliseconds |
| Memory with one project open and no agents | 300 MB |
| CPU while idle | Below 1 percent of one core, averaged over one minute |
| Download size | 100 MB |

## Scale targets

| Resource | Target |
|---|---|
| Files in one project | 100,000 |
| Messages in one conversation | 10,000 |
| Projects open together | 5 |
| Agent sessions running together | 8 |

These are test targets and do not limit users. Memory and startup targets apply to the smaller project above.

## Context measurement

Separate provider-reported values from calculations and estimates, following the [evidence rules](baglam.md). Record the tool version, model, task and result quality with each comparison. A shorter context that produces worse work does not count as a saving.

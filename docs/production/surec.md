# Development and release process

Status — **Approved**

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Test levels | Use unit, integration, end-to-end and performance tests. | Each level finds failures the others miss. | Delegated |
| 2 | Required tests | Require tests for domain rules, permissions, storage migration, handoff and provider adapters. | Mistakes there can damage data or repeat agent work. | Delegated |
| 3 | User scenarios | Base end-to-end tests on the [product scenarios](../product/kullanicilar.md). | Tests should represent work users actually perform. | Delegated |
| 4 | Provider tests | Use recorded exchanges automatically and run live provider tests manually. | Routine checks should not consume a subscription. | Delegated |
| 5 | Test isolation | Run tests with temporary home, settings and project folders. | A test must never touch a contributor's AI setup. | Delegated |
| 6 | Continuous integration | Check formatting, types, dependency boundaries, tests, translations and documentation links from the first product code. | Rules are easiest to preserve from the start. | Delegated |
| 7 | Performance checks | Track performance on the same machine and investigate regressions under [quality decision 8](../product/gereksinimler.md). | Shared build machines produce noisy timings. | Delegated |
| 8 | Dependency checks | Scan dependencies for vulnerabilities and incompatible licenses. | The application receives broad access to local files. | Delegated |
| 9 | Versions | Use semantic versioning with alpha and beta suffixes. | Users can recognize stability and compatibility. | Delegated |
| 10 | Branches | Use one short-lived branch per milestone and combine it into one commit on `main`. | The main history stays readable. | Delegated |
| 11 | External contributions | Accept contributions through pull requests and combine each into one commit. | Contributors cannot write directly to the repository. | Delegated |
| 12 | Commit messages | Write short English messages in the imperative. | This matches the repository language and existing history. | Delegated |
| 13 | Releases | Build packages automatically from a version tag, publish checksums and signatures, and require maintainer approval. | Users can verify a release and publication remains deliberate. | Delegated |
| 14 | Failed release | Withdraw the affected package and publish a corrected version without reusing its number. | One version must always identify the same content. | Delegated |
| 15 | Contributions | Publish setup, contribution, conduct and security reporting guides before inviting contributors. | People need clear expectations and a private path for vulnerabilities. | Delegated |
| 16 | Contribution license | Accept contributions under the project license and require a sign-off statement. | Contributors confirm their right to submit the work without transferring ownership. | Delegated |

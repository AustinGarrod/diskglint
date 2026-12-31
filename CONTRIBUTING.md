# Contributing to Diskglint

Diskglint aims to make a large scan understandable and a cleanup decision
deliberate. Keep the tree, file types and map consistent. Preserve the
user’s previous result on cancellation and failure.

## Report a problem

Use the [issue forms](https://github.com/AustinGarrod/diskglint/issues/new/choose).
Include the version, operating system, filesystem, size mode, scan scope,
steps and expected result. A small reproducible directory layout is ideal.
Replace personal names and paths. Keep private CSV reports, volume names
and screenshots out of public issues.

For a possible security problem, follow [SECURITY.md](SECURITY.md).

## Make a change

1. Follow the [development setup](docs/development.md) and read the
   [architecture](docs/architecture.md). Discuss new platforms, dependencies
   and changes to accounting or cleanup in an issue first.
2. Create a focused branch. Keep platform APIs in the adapters. Avoid file
   I/O, whole-tree traversals and unbounded sorting on the UI thread.
3. Add a regression test for the behavior. Use disposable folders for all
   filesystem changes. Never point a cleanup test at existing user data.
4. Run `./scripts/Test-Local.ps1` or the equivalent commands. For UI changes,
   inspect real frames in both themes and the smallest supported window.
   Include a sanitized image when it helps reviewers.
5. Describe what changed, the checks run, platforms exercised and known
   gaps. Include performance data for changes to hot paths. Update relevant
   docs and regenerate notices if the lockfile or bundled assets change.

All builds, checks and packaging run locally. Do not add hosted CI or
release workflows. Keep commits reviewable and leave generated test data,
local reports and release binaries out of Git.

Contributions are accepted under the project’s [MIT license](LICENSE).

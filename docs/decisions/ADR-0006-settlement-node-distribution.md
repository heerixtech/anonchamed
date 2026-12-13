# ADR 0006 — Settlement node distribution license

Status: Approved on 2026-12-13 by the project owner for Windows x64 and Linux x86-64 settlement executables. Local release preparation authorized.

## Decision

Distribute the tested Windows x64 and Linux x86-64 settlement executables under GPL version 3. The linked SDK inventory includes `GPL-3.0-only` components. Preserve existing upstream license grants, file notices, and the applicable Classpath exceptions. The project's Apache-2.0 decision continues to cover the separate social client, resource node, and operator console. Preserve the upstream settlement template and first-party settlement source grants recorded in [ADR 0001](ADR-0001-native-solochain.md#license-evidence). Any new source license grant requires its own decision and authority from the relevant copyright holders. [GPLv3 sections 5 and 7](https://opensource.org/license/gpl-3.0) · [Classpath exception](https://spdx.org/licenses/Classpath-exception-2.0.html)

This option keeps the tested executable and its benchmark commands. Recipients can modify and redistribute the work under the applicable terms. Distributing the combined work requires preserving notices and providing the Corresponding Source. A separate build without the benchmark CLI could warrant a new licensing review. The earlier dependency graph for that configuration is preliminary evidence. That route requires a new build, linked-code inventory, and interoperability rehearsal. The release's third-party notice ZIP contains the linked-code and validator rehearsal evidence for the chosen binaries.

## Release checks after approval

1. Use the Windows and Linux executables identified by `SHA256SUMS.txt` in `blockchain/target/settlement-release-preparation/codec-filtered/exit-future-adopted/`. The tested archive and license ZIP use the `no-exit-future` suffix. Both executables passed a one-PC Windows and WSL validator rehearsal with a shared raw chain specification.
2. Prepare the release notice with the GPLv3 text, applicable third-party notices, and the link to the exact Corresponding Source. Review the archive against the source definition, including the scripts needed to build, install, run, and modify the released work. Preserve the original notices with the sources and record the patched `sc-service` change. [GPLv3 sections 1 and 4–6](https://opensource.org/license/gpl-3.0)
3. Place the source archive link alongside both executable downloads and provide equivalent access at no additional charge. Keep the source accessible while offering those binaries. Offer the license ZIP and checksum manifest with the downloads. Verify all four checksums after downloading as a recipient. [GPLv3 section 6(d)](https://opensource.org/license/gpl-3.0)
4. Record the tested scope on the release page. The mixed rehearsal used local development validators on a single PC. Keep validator keys and local chain data outside the release files. Verify the default chain and RPC settings before giving public deployment instructions.

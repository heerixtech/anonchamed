# Repository instructions

- Build an independent Polkadot SDK solochain for settlement and a separate peer-to-peer network for social content and resource services. Keep full posts, comments, feeds, and media off-chain.
- Use native Windows PowerShell and Rust MSVC as the development baseline. Check existing tools before installing anything. Obtain approval for system-wide installs, system changes, large compilations, and each new phase.
- Use English for source, comments, identifiers, and documentation. Teach in Indonesian. Before significant changes, explain the feature, design, framework support, affected files, security implications, test plan, and learning outcome. Afterward, report commands, actual results, errors, and reproduction steps.
- Preserve the upstream workspace layout and lockfile. Follow the existing Rust conventions, format with rustfmt, and run scoped checks and tests for changed behavior. For TypeScript, use strict types and follow the existing app conventions once an app exists. Reuse UI components and maintain accessible interaction states.
- Use reviewed libraries and protocols. Protect keys, keep development RPC local, and use development credentials only on local chains. Treat anonymous routing and private payments as experimental until independently reviewed. Keep social, wallet, routing, and resource identities separate.
- Record architecture decisions and their approval status. Discuss trade-offs before changing approved decisions. Update the project status with actual evidence, limitations, and the next milestone.
- Follow [Prompt.md](Prompt.md) for the complete product requirements and roadmap. Use [project status](docs/PROJECT_STATUS.md) as the current phase record.

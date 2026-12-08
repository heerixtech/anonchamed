# Incident response rehearsal

This draft covers the Anonchamed settlement chain, resource network, PWA, and desktop distribution. Confirm named primary and backup contacts for the incident lead, runtime maintainer, validator coordinator, resource operators, release signer, and legal or privacy lead before public operation. Agree on a restricted evidence channel and a separate status channel. The lifecycle follows [NIST SP 800-61 Rev. 3](https://csrc.nist.gov/pubs/sp/800/61/r3/final).

## Triage and evidence

Record the UTC start time, reporter, affected versions and environments, severity, owners, and next decision time. Capture genesis hash, finalized height and hash from multiple observers, peer counts, and relevant resource-node or client logs. For an update incident also retain the artifact digest, release metadata, and verification result. Use restricted storage for unredacted evidence. Remove secrets and unnecessary identifiers from shared copies.

| Trigger | Initial containment | Evidence to resume |
| --- | --- | --- |
| Finality stalls or observers disagree on a finalized hash | Suspend rollout and alerts that imply settlement is healthy. Ask operators for safe local RPC snapshots and compare the same finalized height and genesis. Escalate conflicting finalized hashes immediately. | Operators agree on the same finalized hashes and verify progress after reconnecting peers or replacing affected capacity. |
| Suspected validator, verifier, or release signing key compromise | Notify the relevant key custodians. Coordinate stopping affected signing or update publication. Preserve the distribution and custody timeline and assess quorum before taking validators offline. | Authorized key replacement, verified new trust material, and an approved recovery decision. |
| Unexpected storage payout, voucher redemption, or balance change | Pause affected off-chain workflows and preserve transaction and event details. Compare finalized records with agreed supply, hold, and authorization invariants. | Reproduced and reviewed corrective change, reconciled state, and authorization to resume. |
| Resource data unavailable or privacy exposure | Confirm impact with a fresh reader. Withdraw affected endpoints or route configurations and preserve only necessary evidence. Coordinate communications with the privacy lead. | Fresh digest-verified retrieval or documented mitigation, followed by verification of any updated privacy claims. |
| Update or installer integrity failure | Suspend publication of the affected artifact. Preserve its digest and signature results, then inspect the release process and affected version range. | Candidate passes artifact and signed-version checks and independent smoke tests before republication. |

An incident lead records who approved each containment or recovery decision. Operations involving finalized state or signing authority require the applicable governance approval. Communicate known user impact, steps already taken, and the next update time through the agreed channels.

## Tabletop acceptance

Use the private testnet and assign roles before starting. Rehearse a loss of finality, a simulated signing-key compromise, and a simulated invalid update. Record detection and escalation times, artifact or hash comparisons, the decision to pause or restore, and how operators verified recovery. Close the rehearsal with an owner and deadline for each corrective action. Keep the record with the release candidate's audit evidence.

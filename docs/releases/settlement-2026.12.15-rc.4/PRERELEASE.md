# Anonchamed settlement node 2026.12.15 RC 4

This prerelease is for development and validator rehearsals. It updates
settlement networking and telemetry to libp2p 0.57.1 and Hickory 0.26.4.
A local bounded stream queue replaces futures-bounded in the patched
libp2p components. The combined executables use GPLv3.

## Downloads

Use `anonchamed-settlement-bounded-streams-deterministic-candidate.zip` for
Windows x64 and Linux x86_64. Its SHA-256 is
`b7463467e9ec5e62d505b2b9ba28c7761e047ee4a0be8b04ba848a11f5074bd0`.
The separate source tarball includes the locked dependencies, build
scripts and source/REBUILD.md. The license ZIP includes the executable
and source pairing. Both are also inside the candidate ZIP.

Before extracting, compare the ZIP with the digest above. For all six
downloaded assets, run the following from their directory.

```powershell
Get-Content SHA256SUMS.txt | ForEach-Object {
    $expected, $file = $_ -split '  ', 2
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256 -ErrorAction Stop).Hash -ne $expected) { throw $file }
}
```

```bash
sha256sum -c SHA256SUMS.txt
```

Extract into a separate directory and repeat the check there against the
inner manifest. Checksums alone do not authenticate the publisher.

## Rebuild evidence

On one PC, two empty-target builds and a third build using the scripts
from the ZIP produced identical executable bytes per platform. The
rebuilds used Rust 1.100.1, fixed paths and pinned static libraries.
Both executables report `0.0.0-ffd018bcfa3`. This suffix is a fixed
build stamp. Use the tag and SHA-256 values to identify RC 4.

| Platform | Distribution and rebuild SHA-256 |
| --- | --- |
| Windows x64 | `46f6caf016b59ca077710a16980c1c9b16faa0a466f8196b7d60319e873b5c57` |
| Linux x86_64 | `33ef00d0ecefd02211958b9a0a3af9558a1f22808210204831179eac5b8d7673` |

## Finality and limits

Use one shared raw chain spec because embedded Wasm differs across
platforms. Three Windows validators and one Ubuntu 24.04 WSL validator
used the same Windows-generated spec. All four agreed at finalized
block 4. The remaining three finalized block 7 during a Windows outage.
All four agreed at block 8 after Windows rejoined and block 9 after
Linux restarted. Both restarted nodes retained peer IDs and exited
cleanly. The final block hash was
`0x289e3a7808b3221f461f536f1919c128df5cccf47d7e6640a6c91d0a3b664d74`.
See `settlement-2026.12.15-rc.4-evidence.json` for all checkpoints.

Local DNS, isolated WSL mDNS and rejection of untrusted WSS passed.
Trusted WSS delivery, independent builds with fresh native libraries
and physical multi-host finality remain unverified for this pair.

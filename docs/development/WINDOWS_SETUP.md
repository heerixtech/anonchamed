# Native Windows setup

The 2026-12-07 audit found Windows 11 Pro x64 build 26200, a Ryzen 5 4600G with 12 logical processors, and 16 GiB physical RAM. Windows reported 15.37 GiB usable and 3.84 GiB free at the time. Free disk space was 179.84 GiB on C: and 77.91 GiB on D:. Git 2.37.3.windows.1 and Node.js 22.22.1 were available. Node.js is for later frontend work.

Rust, Cargo, rustup, the MSVC compiler, LLVM/Clang, CMake, and protoc were absent from PATH. The standard Rust, LLVM, and CMake directories checked were absent. Visual Studio Installer's `vswhere` returned no instance with the x64/x86 C++ toolset, and the standard Windows Kits 10 library directory was absent.

| Prerequisite | Build evidence |
| --- | --- |
| Visual Studio C++ Build Tools and Windows SDK | Rust's native MSVC target requires the linker and Windows import libraries. The template also compiles C and C++ dependencies. |
| Rust 1.100.1 MSVC, `rust-src`, and `wasm32v1-none` | The versioned Rust distribution manifest lists all three artifacts. Wasm builder 36.0.0 prefers this Wasm target when installed. Upstream template CI installs `wasm32-unknown-unknown`, which the builder can use as a fallback. |
| LLVM/Clang with x64 `libclang.dll` and `libclang.lib` | The template enables default RocksDB features and the lockfile includes `librocksdb-sys` with bindgen. Keep LLVM's import library in the sibling `lib` directory and set `LIBCLANG_PATH` to `bin` for the current session. The first build stopped at `clang-sys` when the import library was missing. |
| Protobuf compiler | Locked `litep2p 0.17.0` invokes `prost-build`. Verify `protoc --version` or point `PROTOC` to the installed executable. |
| Native Windows Perl | The Phase 1 Windows dependency graph enables vendored OpenSSL through litep2p's WebRTC dependencies. Its build script accepts `OPENSSL_SRC_PERL`. Verify `IPC::Cmd` in native Perl. The locked OpenSSL source bundles a fallback copy of `Text::Template`. |
| CMake and `llvm-config` | Check availability if a native build script asks for either. The pinned lock and reviewed build scripts do not establish either as a prerequisite for the initial default build. |

Use an x64 Visual Studio Developer PowerShell and verify `cl.exe`, `link.exe`, the Windows SDK libraries, `clang --version`, and `protoc --version`. After setup approval, configure the versioned Rust toolchain:

```powershell
rustup toolchain install 1.100.1-x86_64-pc-windows-msvc --profile minimal --component rust-src --target wasm32v1-none
rustc +1.100.1-x86_64-pc-windows-msvc -vV
rustup target list --installed --toolchain 1.100.1-x86_64-pc-windows-msvc
```

## Phase 1 tool locations

The installed Visual Studio Build Tools 2022 17.14.45 provides MSVC 14.44.35207 and Windows SDK 10.0.26100.0. Rustup 1.29.3 provides the pinned Rust host, `rust-src`, and the Wasm target. Clang 23.1.7, protoc 36.2, and Strawberry Perl 5.42.3.1 are available as user-local tools. The native Rust and Wasm smoke compilations passed.

In an x64 Visual Studio Developer PowerShell, run the following from the repository root to reproduce the build environment:

```powershell
$toolsDir = Join-Path $env:LOCALAPPDATA 'Anonchamed\toolchain'
$env:LIBCLANG_PATH = Join-Path $toolsDir 'llvm-23.1.7\bin'
$env:PROTOC = Join-Path $toolsDir 'protoc-36.2\bin\protoc.exe'
$env:OPENSSL_SRC_PERL = Join-Path $toolsDir 'strawberry-perl-5.42.3.1\perl\bin\perl.exe'
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
$env:Path = "$env:LIBCLANG_PATH;$cargoBin;$env:Path"
$env:LC_ALL = 'C'
Set-Location blockchain
cargo +1.100.1-x86_64-pc-windows-msvc build --locked --release -p solochain-template-node -j 2
```

Use 30–60 GiB as a provisional budget for toolchain, registry cache, build output, and temporary files. This is a planning estimate. Close memory-heavy applications before building and begin with two Cargo jobs. Monitor available memory, disk, and paging. Retry with one job if memory pressure causes a failure. Initial compilation may take hours on this host. Record the actual build time, disk growth, and any MSVC, libclang, protobuf, path-length, or linker errors. Upstream template CI covers Linux and macOS, so a local native build and node run are required to establish Windows compatibility.

Sources: [Rust MSVC prerequisites](https://rust-lang.github.io/rustup/devel/installation/windows-msvc.html), [Rust 1.100.1 manifest](https://static.rust-lang.org/dist/channel-rust-1.100.1.toml), [Wasm builder 36.0.0](https://docs.rs/crate/substrate-wasm-builder/36.0.0/source/src/prerequisites.rs), [bindgen requirements](https://rust-lang.github.io/rust-bindgen/requirements.html), [litep2p build script](https://docs.rs/crate/litep2p/0.17.0/source/build.rs), [template CI](https://github.com/paritytech/polkadot-sdk-solochain-template/blob/620fd9445943d470a107232ed83d9fd842025277/.github/workflows/ci.yml).

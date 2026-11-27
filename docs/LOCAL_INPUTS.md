# Local build inputs

This source-only checkpoint imports [VIctory-NVIDIA d12eb1b](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/d12eb1b23da4cad2f551a3dd49e82a87e564122a) with its code license and attribution. The upstream asset policy identifies the BCPack table as a separately supplied, non-code input.

The full application will fail to compile from a fresh clone until an authorized local copy of the table is present. The code reads it at compile time from `crates/victory-formats/src/bcpack-tables.bin`. To verify your authorized copy, use `Get-FileHash -Algorithm SHA256 -LiteralPath <local-file>`. The pinned input was 77,982 bytes and had SHA-256 `1f1d4760419202bb5672f0c428ce51e456b5d08fbaec8f371d043fd94e01c36b`.

Copy an authorized matching file to that location locally before running `cargo build --release --locked -p victory`. The file remains ignored and fails the export's tracked-file policy. The source-only checkpoint does not distribute a substitute. Game and NVIDIA SDK inputs remain separate and locally supplied.

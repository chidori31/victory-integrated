# Provenance and publication boundaries

## Scope and current status

This checkpoint exports the source tree of trustno1-coder/VIctory-NVIDIA at d12eb1b23da4cad2f551a3dd49e82a87e564122a as an independent root. The imported code retains the upstream license, notices, and README. The BCPack table and upstream ancestry are excluded from the export. See [local build inputs](LOCAL_INPUTS.md).

## Working base and attribution

The proposed working base is **[trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)**, pinned to **[`d12eb1b23da4cad2f551a3dd49e82a87e564122a`](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/d12eb1b23da4cad2f551a3dd49e82a87e564122a)**. This identifies a source revision, not a promise to follow a moving `main` branch.

The supplied operator report identifies a locally built executable with SHA-256:

```text
BD7CBA9F371E212DF8477DE0696242A076B4B6EDBAD123679E14E6C995CE1FD2
```

The report describes `cargo build --release --locked -p victory`, Rust 1.98.1, MSVC x64, Windows SDK 10.0.26100.0, and `CARGO_PROFILE_RELEASE_DEBUG=0`. These are reported Windows build facts; this handoff did not reproduce that binary.

**[Marvisak/VIctory](https://github.com/Marvisak/VIctory) is the foundational project.** Credit the immediate NVIDIA donor and retain its existing attribution chain. Its [pinned README](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/d12eb1b23da4cad2f551a3dd49e82a87e564122a/README.md) identifies [readmet3xt-lab/foxhound](https://github.com/readmet3xt-lab/foxhound) as its intervening base and credits additional contributors and forks. Retain that README's credits and `docs/README-foxhound.md`; this document does not replace them. A new integration name does not make inherited runtime, graphics, shader, or optimization work original to the integrating project.

## Earlier integration work

| Identifier | Recorded role | Treatment on the new base |
| --- | --- | --- |
| `d80ff395d496facc8f84c2199b0910252822cf3f` — I3 | Historical integration and comparison build | Preserve as a control; do not merge its whole tree into d12. |
| `ba9df4ad1320305f6d8bfecd6fa72ef450fc8fc0` — G1 | Independent integration-side depth-publication fix and synthetic reproducer, parent I3 | Ported in local candidate `1b0d5657fb5792c8b8cccfa4202a9aee48cb2cea`. The private source-export includes the attributed G1 diff for experimental I4. |
| `40150eb732614b92f5264829c961a1b6b5524b70` | NVIDIA record-count adaptation; parent I3 | Credit donor work and the adaptation separately; not an independent invention. |
| `e765c7a1daf10265376cc0c7034dce11d4a3bee3` — N3 | Diagnostic work | Preserve separately; do not describe it as an integrated performance fix. |

The I3, G1, record-count and N3 identities were verified against local Git objects. The separate I3-based G1 and record-count candidates have I3 as their parent. No public commit URLs are asserted for these local revisions. Inspect each actual diff, author record, dependency, and test attachment before importing it. Use verified source URLs and `Ported-from` attribution for adapted commits; preserve author identity and distinguish the porting author from the original author.

D1's contiguous descriptor-run handling already exists in the donor. Guarded descriptor tracing and [PR #30's thread-ticket work](https://github.com/trustno1-coder/VIctory-NVIDIA/pull/30) are donor contributions, not new integration claims.

## Evidence and bounded G1 acceptance

The operator reported playable progression through prison, bank, and boat scenes with accumulated cache; a separate full warm-up was not run. Gameplay images and an approximately 20 FPS overlay establish observations of the final composition, not correct execution of every shader or independently verified displayed-frame performance. README test totals do not qualify the entire d12-based integration. The reported G1 result of 597 passing tests, 16 ignored tests, and clean policy/Clippy checks belongs to that earlier candidate and environment.

The [pinned host implementation](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/d12eb1b23da4cad2f551a3dd49e82a87e564122a/crates/victory-gpu/src/host.rs) still defers depth-plane publication to list close. Its internal pass changes graphics state, and its SRV ring uses `PLANE_VIEWS = 256`. Before accepting a G1 port:

1. Reproduce the same-list depth failure on d12 with the existing split-list control, then verify the isolated port against the established pixel oracles. Avoid importing unrelated I3 changes.
2. Extend the restoration test with a shader that actually consumes root constants, a root CBV, and resource/sampler descriptor tables. Exercise real heap changes and a subsequent guest draw without guest rebinding, retaining the RTV replacement check. Changing root signatures invalidates previous arguments; changing heaps invalidates descriptor-table state. See Microsoft's [root-signature semantics](https://learn.microsoft.com/en-us/windows/win32/direct3d12/using-a-root-signature) and [heap semantics](https://learn.microsoft.com/en-us/windows/win32/direct3d12/setting-descriptor-heaps).
3. Verify descriptor lifetime across exhaustion and list boundaries with distinct synthetic resources. Increased inline-pass frequency must not overwrite descriptors still referenced by pending GPU work. Run the small relevant validation set with GBV `FLAGS_NONE`: previous `DISABLE_STATE_TRACKING` runs omitted resource-state validation, although descriptors and heaps remained checked. See [Microsoft's GBV flag definition](https://learn.microsoft.com/en-us/windows/win32/api/d3d12sdklayers/ne-d3d12sdklayers-d3d12_gpu_based_validation_flags).

The local port passed all three checks and the targeted RTX 5060 Ti and WARP runs with the debug layer and GBV `FLAGS_NONE`. Workspace validation remains incomplete. The two observed indirect-test failures were reproduced on unmodified d12.

## Source and publication handling

The donor declares `GPL-3.0-or-later` in its manifest and README. Preserve the [source LICENSE](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/d12eb1b23da4cad2f551a3dd49e82a87e564122a/LICENSE), copyright notices, dependency notices, retained credits, and publishable author history. Record integration changes and verified origin metadata without relabeling inherited code.

The donor's [asset policy](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/d12eb1b23da4cad2f551a3dd49e82a87e564122a/docs/asset-policy.md) explicitly excludes `crates/victory-formats/src/bcpack-tables.bin` from its repository license. Its presence upstream is not publication clearance. Exclude that file from a new export unless its redistribution basis is established separately; document any resulting build limitation without weakening existing policy enforcement.

Keep game files, extracted or translated game shaders, caches, saves, screenshots, traces, dumps, credentials, and local secrets outside the publication package. Review the proposed upload history as well as its current tree. If that history contains excluded material, prepare a clean, attributed export for the new repository while preserving the original checkout and history locally. Do not rewrite or force-push the original repository. Any later publication record must identify the actual uploaded revision and its checks; this handoff records no such upload.

## T1 and I6

Local I6 commit: `5cf27b01d76cf3b763153b85f745d0f60a2a4748`. T1 production change: `21845604a90eb31ff8e296b76425f4b206870dcc`. The private export reapplies the three original T1 commits on the audited I5 source export and preserves their authors. The release is a local artifact, with app-local Agility SDK used only by the separate GPU tests.

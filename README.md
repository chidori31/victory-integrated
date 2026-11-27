# VIctory Integrated

**Compatibility fixes, GPU correctness tests, and performance research for Xbox Series software on NVIDIA hardware.**

This project develops and validates a focused integration of the VIctory compatibility layer on a Ryzen 5 8400F and an RTX 5060 Ti with 8 GB of VRAM. The engineering target is a correctly rendered, responsive game at 30 application-rendered frames per second, with frame generation disabled.

The current working base is [VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA) at [d12eb1b](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/d12eb1b23da4cad2f551a3dd49e82a87e564122a). The underlying runtime and much of its NVIDIA support come from upstream projects. This repository's contribution is documented separately: targeted fixes, independent GPU reproducers, integration decisions, and measurements on the local test machine.

## Current milestone

**The pinned NVIDIA build has reached controllable prison, bank, and boat sequences on the 8 GB test GPU.** The repeated run used the cache accumulated during the first run. The player reported approximately 20 FPS during the boat mission; one saved overlay observation showed 20.8 FPS and 48.1 ms per frame.

These are gameplay observations and runtime-counter readings. They are not a verified 30 FPS benchmark. Bank scenes still show substantial slowdowns, and dark surfaces and other visual artifacts remain under investigation. The measured configuration includes the donor's ambient-light approximation and its existing policy for excluded ray-tracing and water-lighting passes.

Snapshot: **27 November 2026**. See [benchmark evidence and measurement rules](docs/BENCHMARKS.md).

| Area | Current evidence | Limit |
| --- | --- | --- |
| Gameplay progression | Prison, bank, and boat sequences reached with player control | Whole-game compatibility is unverified |
| Boat performance | Player observation around 20 FPS; overlay snapshot at 20.8 FPS | A separate 25 s recording contains 333 display marks at 13.46 marks/s, p50 69.89 ms, p95 109.99 ms, and p99 162.29 ms. Capture completeness is unverified. |
| Bank performance | Overlay readings include 18.6, 11.0, and 3.5 FPS in different views | Different views and times are not a controlled A/B comparison |
| NVIDIA shader thread numbering | A local 32×2-group GPU test recorded 64/64 written elements with the donor correction, versus 32/64 with the old path | This test does not establish every output value or all group shapes |
| Same-list depth visibility | A separate G1 candidate corrects a reproducible stale-depth failure on RTX and WARP | The I3 candidate remains separate. A d12 port passed targeted synthetic tests and awaits gameplay validation. |
| 30 rendered FPS | Engineering target | Not achieved as a sustained, validated result |

## Engineering work

### Depth visibility within a command list — G1

The I3 control allowed a depth texture to remain stale after its UAV twin had been written. A dependent draw in the same command list produced the wrong pixel mask. Splitting the work into separate lists with a wait produced the expected result, isolating a visibility problem.

The G1 candidate publishes the written depth plane before the dependent use and restores affected graphics state. Its local test records report the expected masks for both depth-format families on RTX and WARP, with ordinary debug-layer checks and a separate GPU-based-validation configuration. The reported full workspace result is **597 passed, 0 failed, 16 ignored** for that candidate.

This is a correctness result. Its gameplay comparison did not establish an FPS gain or resolve all lighting artifacts. The existing GPU-based-validation run disabled resource-state tracking; a small validation run with full state tracking, root-argument restoration coverage, and descriptor-lifetime stress are required before adapting it to the new base.

### NVIDIA structured-view record count

A separate donor adaptation addresses an observed mismatch between bytes and structured elements: an I3 test at stride 16 reported 48 records where 12 were expected. The corrected dispatch returned 12 on RTX and WARP. The candidate remains separately identified; its availability does not mean that it is necessary on, or already integrated into, d12eb1b.

### Independent diagnostics and experiments

The project has recorded a mesh-PSO wait on the critical path of a multi-second I3 frame, traced color before and after scaling, and compared GPU readbacks with independent expected results. Experiments are kept when they are useful, including negative results: a texture-layout buffer-reuse prototype was rejected after regressions on other workloads. A readback experiment remains separate because synthetic improvements have not established a gameplay benefit.

The separate W1 experiment preserved identical texture-queue ordering and lowered synthetic runtime in saturated retry batches. Gameplay impact remains unmeasured. The bounded proposal and its acceptance criteria are in [Original work](docs/ORIGINAL_WORK.md).

## Working base and preserved controls

| Revision | Role | Integration status |
| --- | --- | --- |
| d12eb1b23da4cad2f551a3dd49e82a87e564122a | Pinned VIctory-NVIDIA working base | Source of the observed prison/bank/boat run |
| d80ff395d496facc8f84c2199b0910252822cf3f | I3 historical control | Preserved for targeted regression comparisons |
| ba9df4ad1320305f6d8bfecd6fa72ef450fc8fc0 | G1 depth-visibility candidate | Separate branch; parent is I3 |
| 40150eb732614b92f5264829c961a1b6b5524b70 | Structured-view record-count candidate | Separate branch; parent is I3 |
| e765c7a | N3 offline wave32 diagnostics | Diagnostic work, not a gameplay-qualified integration |

N3 is archived locally as e765c7a1daf10265376cc0c7034dce11d4a3bee3. Complete identities, attribution, and verification boundaries are recorded in [Provenance](docs/PROVENANCE.md).

## Test machine and observed launch profile

| Component | Recorded configuration |
| --- | --- |
| CPU | AMD Ryzen 5 8400F |
| GPU | NVIDIA GeForce RTX 5060 Ti, 8 GB |
| System memory | 32 GB |
| Operating system | Windows 11 |
| Driver | NVIDIA 621.40; Windows driver version 32.0.16.2140 |
| D3D12 runtime for the observed NVIDIA run | System runtime 10.0.26100.10068 |
| Guest profile | Series S |
| Frame cap | 30 |
| Upscaling | Native game upscaler; DLSS disabled |
| Frame generation | Disabled, including the additional generation multiplier |
| Lighting profile | Donor ambient approximation: 0.8 / air 1.5 / specular 1 |
| Water-lighting policy | Donor policy retained; excluded passes remain excluded |

The source-built d12eb1b executable used in the recorded run has SHA-256:

~~~text
BD7CBA9F371E212DF8477DE0696242A076B4B6EDBAD123679E14E6C995CE1FD2
~~~

A modified integration must receive its own source commit, executable hash, effective-settings manifest, and test record. This hash must never be reused as the identity of a new build.

## Build and reproduce

The pinned source declares Rust **1.98.1** and the **x86_64-pc-windows-msvc** target. The recorded Windows build used MSVC x64 and Windows SDK 10.0.26100.0. From the source checkout:

~~~powershell
rustup show
cargo build --release --locked -p victory
~~~

The observed executable was built with CARGO_PROFILE_RELEASE_DEBUG=0. A profiling build with symbols is a different artifact and must retain matching PDBs and a separate manifest.

Retain the pinned upstream build instructions when importing this README. Some binary inputs and optional SDK components require their own provenance and local setup. A source-only export that omits an unresolved input must document that dependency and report its clean-clone build status explicitly. This source export excludes the upstream BCPack table. A fresh clone requires an authorized local table to build the full application. See [Local build inputs](docs/LOCAL_INPUTS.md).

Game files, extracted shaders, pipeline libraries, saves, raw GPU captures, and credentials are not part of the repository. Reproduction uses locally supplied inputs. CPU tests and synthetic GPU fixtures should be runnable independently of game assets wherever the existing project permits it.

## Validation and performance policy

- A compatibility change starts with a specific failure and an independent expected result. Shader validation and successful PSO creation are intermediate checks; GPU execution and readback establish additional facts.
- Hardware tests record the actual adapter, runtime, validation flags, and any skipped path. WARP coverage is listed separately from NVIDIA coverage.
- Performance runs use the same scene, settings, cache policy, and measurement window. Diagnostic captures and clean timing runs have separate roles.
- Required draws, dispatches, and memory-ordering semantics are preserved. A faster counter obtained by omitting work is not an accepted optimization.
- Results belong to an exact candidate. A green suite on I3 or G1 does not qualify the current NVIDIA integration.
- AI assistance is part of the workflow. The contributor remains responsible for code review, attribution, verification, and accurate reporting.

## Next milestones

1. Establish a reliable capture of the boat route and the slow bank views on the pinned NVIDIA base.
2. Measure and, if material, remove redundant texture-queue sorting and prefix materialization while preserving service order.
3. Adapt G1 only after reproducing the stale-depth failure on the new base and checking graphics-state restoration and descriptor lifetime.
4. Use a measured critical path to choose the next optimization: PSO preparation, CPU submission, texture scheduling, memory traffic, or GPU work.

## Attribution and license

The foundational project is [Marvisak/VIctory](https://github.com/Marvisak/VIctory). The current working snapshot comes from [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA), which retains contributions and knowledge from other VIctory forks, including foxhound. Their contributions and upstream notices must remain credited.

The pinned workspace declares **GPL-3.0-or-later** for its code. Preserve the upstream LICENSE and applicable notices; separately supplied third-party components retain their own terms. This repository does not claim ownership of the game or proprietary SDK content. See [Provenance](docs/PROVENANCE.md) for the distinction between inherited work, donor adaptations, and local engineering.

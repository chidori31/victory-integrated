# VIctory Integrated

**GPU correctness fixes and measured performance engineering for Xbox Series software on NVIDIA hardware.**

VIctory Integrated develops a focused integration of the VIctory compatibility layer on a Ryzen 5 8400F, an RTX 5060 Ti with 8 GB of VRAM, and 32 GB of system memory. The target is a correctly rendered game at 30 application-rendered FPS with frame generation disabled.

The working base is [trustno1-coder/VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA), pinned to [d12eb1b23da4cad2f551a3dd49e82a87e564122a](https://github.com/trustno1-coder/VIctory-NVIDIA/commit/d12eb1b23da4cad2f551a3dd49e82a87e564122a). Foundational runtime work and inherited NVIDIA fixes remain attributed to their authors. This project's work is identified by specific patches, reproducible failures, GPU readbacks, and recorded integration decisions.

## Current status

**Playable progression through prison, bank, and boat sequences has been reported on the pinned NVIDIA build.** A new local G1 candidate corrects a reproducible same-command-list depth-visibility defect, passes its targeted GPU matrix, and has completed one controllable boat run without newly observed visual defects.

The goal of sustained 30 FPS is still open. The new boat capture for G1 recorded 431 display intervals over 24.752 seconds, or 17.41 registered intervals per second. This was one run, not a demonstrated performance improvement caused by G1. Long frame intervals and incomplete capture reconciliation remain part of the investigation.

**Snapshot: 28 November 2026.** The results include the recorded Windows captures and the I4 qualification.

## Original engineering: depth visibility — G1

The d12 control deferred publication from a written UAV depth twin until the command list closed. A draw that consumed depth earlier in the same list observed stale values. The reproducer separated this from a general rendering failure: splitting the work into lists with an explicit wait produced the expected pixel masks.

The local G1 port publishes the modified plane before dependent use, restores the graphics bindings changed by the internal pass, and retains immutable descriptor pages with the HostList. Its verification covers three contracts:

| Contract | Reproducer and recorded result |
| --- | --- |
| Same-list visibility | Two depth-format families fail on d12 and match all five expected masks after the port. Repeated reads add no conversion; a newer native clear survives. |
| Graphics-state restoration | A subsequent shader, without guest rebinding, reads root constants, CBV, SRV and a dynamic sampler. Result mask 15 confirms all four inputs. The test distinguishes the original RTV from a replacement. |
| Descriptor lifetime | Five distinct depth twins use three descriptor pages at a test capacity of two entries per page before first submission. All five pixel checks pass. |

There are **four unique targeted tests**, each run on RTX and WARP with the debug layer and separately with full GBV FLAGS_NONE: **16 successful test invocations across four configurations**. These synthetic runs used app-local Agility SDK 619. The gameplay smoke used the system D3D12 runtime.

G1 commit:

~~~text
1b0d5657fb5792c8b8cccfa4202a9aee48cb2cea
~~~

Recorded G1 executable SHA-256:

~~~text
D0C8B7F0BEBB7F03C80D674C169A89FC7F76E6914A532AA8D47FC33839C0A35D
~~~

**Integration status:** G1 accepted in experimental I4 at 1b0d5657. The d12 control stays pinned. The list-owned descriptor pages retire through the existing Detached/Flight completion path.

## Original experiment: texture-queue ordering — W1

Source inspection found avoidable sorting when retry entries already fill the entire output budget of Due::ordered. W1 preserves the existing retry sort and ordering metadata, skips sorting unused fresh entries, and materializes only the selected output prefix.

The implementation passed 128 complete order/metadata comparisons and its targeted Rust test. A saturated synthetic case improved from a median of 558.1 to 276.6 microseconds per call. However, the fast path activated **zero times in 1,224 recorded gameplay calls**. Four microbenchmark shapes taken from observed queue sizes showed no meaningful median improvement.

**Decision: REJECTED_FOR_MEASURED_BOAT_WORKLOAD. W1 is retained as a separate experiment.** Its slower gameplay B capture does not establish a patch-induced regression. The decisive result is that the proposed optimization mechanism was inactive. Its frequency in other scenes remains unknown.

## Recorded boat measurements

These rates are calculated from intervals between registered Application displays, not from the reciprocal of median frametime. The runs are descriptive and do not establish causal A/B gains. Full details and capture limitations are in [Benchmarks](docs/BENCHMARKS.md).

| Run | Intervals / span | Registered interval rate | Mean interval | p50 / p95 / p99 |
| --- | --- | ---: | ---: | --- |
| d12 control | 363 / 24.537 s | 14.79/s | 67.60 ms | 60.18 / 105.05 / 140.76 ms |
| W1-A v2 | 305 / 24.352 s | 12.52/s | 79.84 ms | 69.98 / 130.03 / 395.62 ms |
| W1-B v2 | 285 / 24.662 s | 11.56/s | 86.53 ms | 75.12 / 134.99 / 482.40 ms |
| G1 candidate | 431 / 24.752 s | 17.41/s | 57.43 ms | 50.05 / 65.05 / 186.94 ms |

The operator confirmed comparable boat segments and no new visible lighting, water, or object defects on G1. One run per variant and uncalibrated diagnostic/cache effects prevent attributing the differences to the patch. G1 has the highest recorded rate and lowest p50/p95 here, while its p99 exceeds the control's.

## Validation status

| Check | Recorded status |
| --- | --- |
| Release build and asset policy | PASS |
| G1 targeted RTX/WARP debug-layer and full-GBV matrix | PASS, four tests in each configuration |
| G1 controllable boat smoke | One completed measurement window; no newly observed visual regression |
| Workspace | Two known baseline failures. The interrupted shader package was finished separately with 152 passes and one ignored |
| Two indirect-test failures | Reproduced with the same values on clean d12 |
| Strict Clippy | FAIL; the targeted release comparison reports the same 26 errors on d12 and I4 |
| Repeated performance comparison, bank in this cycle | NOT_RUN |

The two baseline test failures are host_list_budget_starts_empty_at_each_submission and warp_batch_charges_every_execution. The full workspace is not green. A diagnostic occurring on an unchanged line is not, by itself, proof that its cause predates a patch; compare like-for-like baseline results before classifying it.

## Next investigation: submission and copy-back — W2

The new trace contains submission waits and relay-side memory merge work. It has not yet established the exact dependency that delays the next submission.

A bounded source-level candidate exists: Batch already collects the submission's refresh spans, but the retry path in settle_stale rebuilds that structural plan. W2 would reuse the plan while keeping fresh write-watch queries, current pending-writer checks, merge behavior, ordering and fallback intact. It is **NOT_IMPLEMENTED / NOT_RUN**. Profile the relevant retry path before implementing it; stop if it is inactive or immaterial. See [Next memory experiment](docs/NEXT_MEMORY_EXPERIMENT.md).

## Reproduction profile

Recorded configuration: Windows 11; NVIDIA 621.40 / 32.0.16.2140; system D3D12 10.0.26100.10068; Series S; cap 30; native upscale; DLSS, FG and FG X disabled. Ambient approximation remains 0.8 / air 1.5 / specular 1, with the donor WATER_LIGHT policy unchanged. VICTORY_GPU_TIMING and global wave-wide are unset. Performance captures have the debug layer and GBV disabled.

The source pins Rust 1.98.1 and x86_64-pc-windows-msvc. Recorded builds used MSVC x64 and Windows SDK 10.0.26100.0:

~~~powershell
rustup show
cargo build --release --locked -p victory
~~~

The source-only export excludes the BCPack table while its redistribution basis remains unresolved. A complete clean-clone build therefore requires a permitted local copy of that input. This limitation is documented rather than replaced with a dummy file. Preserve the upstream build documentation and local-input checks.

## Attribution and project records

The foundational project is [Marvisak/VIctory](https://github.com/Marvisak/VIctory); the immediate base is VIctory-NVIDIA, retaining its foxhound and other contributor credits. Preserve the upstream LICENSE, copyright notices, and donor attribution. The workspace declares GPL-3.0-or-later for its code; separately supplied components retain their own terms.

This private source-export descends from audited checkpoint cb35d3e82a7ceb115c8e21cbefe03d490463a7c9 and includes the attributed G1 source diff. Its Git SHA identifies the export history. The local I4 artifact is keyed to the port commit above.

Game files, extracted shaders, pipeline caches, saves, raw captures and credentials remain outside the source repository. AI-assisted changes are reviewed and validated as engineering contributions; inherited work is credited separately. [Provenance](docs/PROVENANCE.md) records branch identities and evidence boundaries.

## I5 · placed descriptor normalization

I5 adds D2 on experimental I4. Local commit 102efcdc4b3867feb0ccffac87203892a551fcea. D2 reduces duplicate placed descriptor keys caused by padding, preserving initialized fields and conservative handling of unknown dimensions. On RTX 5060 Ti and WARP, an independent shader read/write test passed with the debug layer and with full GPU-based validation. Rewriting the guest descriptors and reusing the old guest addresses preserved the three expected readback values. The integrated placed test group passed 10 tests. Sustained gameplay memory or speed effects are pending.

See [Engineering principles](docs/engineering-principles.md).

## Experimental I6

The local I6 candidate combines I5 with T1. T1 delivers texture mapping and write notifications to every live view heap. A synthetic two-heap texture test passed on RTX 5060 Ti and WARP with full GPU-based validation. It checks the original pixels in previously recorded and in-flight work and the new pixels after the normal update. I6 gameplay testing is pending. W2 and M4 diagnostics are separate from I6.

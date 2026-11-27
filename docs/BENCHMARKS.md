# Benchmark status and controlled rerun: d12eb1b

## What the evidence supports

There is no demonstrated stable 30 FPS result. The available material contains operator observations, isolated overlays, and an early PresentMon excerpt whose completeness is unknown. These are different measurements and must remain distinguishable. This export includes a verified summary of the separately recorded boat window.

| Evidence | Reported result | Evidentiary status and limit |
| --- | --- | --- |
| Boat, operator observation | Approximately 20 FPS | An observation, not a measured distribution or sustained-rate result. |
| Later boat overlay, around 20:54 | 20.8 FPS | One overlay snapshot. Its time window differs from the early PresentMon excerpt. |
| Bank overlays | 18.6, 11, and 3.5 FPS | Three snapshots; they do not establish a scene average, percentile, or repeatable regression. |
| Early PresentMon excerpt, 20:41:17–20:41:43 | 84 rows; 83 intervals spanning 24.232 seconds; 83 / 24.232 = 3.43 intervals/second; median interval 455.03 ms | Arithmetic for the recorded excerpt only. Capture completeness and correspondence to the title counter remain unknown. |
| Boat PresentMon window, 20:58:54.596–20:59:20.358 Moscow time | 333 Application display marks, 332 intervals over 24.667 s, 13.46 marks/s. Median 69.89 ms, p95 109.99 ms, p99 162.29 ms. No recorded focus loss. | CSV parsed for the recorded PID and one swapchain. WPR stop returned 0x80071069. ETL and independent event completeness check unavailable. |

Do not reconcile the early excerpt with the later boat overlay by assuming they describe the same interval. An observed difference between recorded displayed frames and a title FPS counter needs synchronized evidence and metric definitions. These captures leave stable 30 FPS and the bottleneck open.

## Preserve the experiment

If the live process is still available, preserve it. Record its PID, executable path, effective environment, current save, scene, and camera before any transition. Do not restart it merely to tidy the experiment. The next scenarios are limited to the existing boat scene and the existing bank scene at two documented angles. Do not add a third location, invent a route, or substitute another save.

For every prospective run, record the full base SHA behind `d12eb1b`, the executable hash/build identity, and any candidate change separately. Capture the effective environment, including defaults and inherited settings, rather than only a launch script. Keep `FG=0`; preserve the existing `WATER_LIGHT` policy and include ambient lighting in the workload. Hold save, resolution, presentation mode, camera, and graphics settings constant. State a cache policy before comparing runs; do not clear caches casually.

Label application and driver cache states separately. A newly started application can still use warm driver caches: “application cold / driver warm” is a meaningful label. A retained process is not a cold launch. If cache state is unknown, say so and avoid claiming a cold-versus-warm comparison.

## One owned capture preflight

Use only an already available recorder. Do not install or configure a new profiler as part of this handoff. First inspect session state with `wpr -status profiles collectors -details` and, when available, `logman query -ets`. These are queries; an existing session is not permission to stop it. Do not use `wpr -cancel`, a blanket stop, or an unknown-session cleanup. WPR documents that cancel discards the current recording without saving it: [WPR commands](https://learn.microsoft.com/en-us/windows-hardware/test/wpt/wpr-command-line-options), [logman query](https://learn.microsoft.com/en-us/windows-server/administration/windows-commands/logman-query).

Run one short, owned start–work–stop capture on a known fixture, preferably through the same Victory path, using an existing writable output location. Five to ten seconds is a proposed preflight duration, not an existing result. Record start and stop status. Stop only the recording successfully started for this test; preserve other sessions.

PIX Timing Capture is an option only if already available. It also consumes ETW data, so it is not a guaranteed escape from the WPR failure. Select Timing Capture explicitly. Programmatic collection requires performance logging permissions and `WinPixTimingCapturer.dll`; GPU Capture's `WinPixGpuCapturer.dll` setup is a different path. Verify that capture APIs are enabled rather than compiled into no-op stubs. See [PIX programmatic capture](https://learn.microsoft.com/en-us/windows/pix/get-started/programmatic-capture) and Microsoft's [ETW-based timing implementation](https://devblogs.microsoft.com/directx/introducing-dxtimingcapturelibrary/).

Require the resulting file to open and contain the expected PID, interval, known workload events, and required CPU/GPU data. Retain error and event-loss diagnostics. File existence alone does not pass this gate. Use matching PDBs for the exact `debug=0` base executable; never substitute an older PDB. If matching symbols are unavailable, label function attribution unavailable. PIX documents its symbol and GPU-lane requirements in the [Timing Capture overview](https://learn.microsoft.com/en-us/windows/pix/timing-captures/timing-captures-overview). A native-only fixture success does not certify Victory capture compatibility. If the gate fails, preserve evidence and mark profiling blocked.

## Comparable performance runs

After the preflight, use the same short, documented measurement window for boat and each bank angle. Record transitions separately. If a comparable route and state reset are actually available, use a minimal counterbalanced sequence, such as base–candidate followed by candidate–base. Repeat each condition twice initially; expand only to resolve observed variance. If comparability cannot be restored, report descriptive runs rather than an A/B performance conclusion.

For each run, report eligible frame/interval counts, elapsed duration, explicitly defined frame rate, and frame-time median, p95, and p99. Derive an interval rate from counted intervals divided by their elapsed span. Do not call the reciprocal of median frame time “average FPS.” With small samples, tail percentiles and especially a 1% low are unstable; disclose sample size and the calculation convention. Preserve raw records, dropped-event information, PID selection, exclusions, and timestamps. These are required future outputs, not artifacts asserted to exist here.

Keep correctness validation, including GPU-based validation (GBV), separate from performance measurement. Record whether validation, overlays, or profiling were active. Until measured, flag profiling overhead as **not calibrated**; do not attribute all observed slowdown to Victory.

## Attribution rules

Report actual active work on the frame's critical path. Separate CPU execution from waits and GPU execution from queue delay. Overlapping CPU/GPU work, parallel queues, and nested regions cannot be added as independent frame costs. A slow snapshot motivates investigation; only a valid, aligned trace can connect a delay to the work that determines completion. No optimization claim is accepted solely because a counter increased in a different window.

## NVIDIA integration cycle

A second boat capture used the exact pinned executable and a copied save and cache. Its live PresentMon CSV contains 364 Application display marks from one swapchain. The 363 intervals span 24.537 s, yielding 14.79 recorded display intervals per second. Median, p95 and p99 are 60.18, 105.05 and 140.76 ms. The recorder saw no focus change. WPR saved an ETL for the same interval. Independent offline decoding covered only part of the window, so the full series remains subject to that limitation. The bank angles were not recorded in this cycle. The diagnostic trace identifies submission and relay work but leaves their exact contribution on the critical path open.

The W1 texture-queue ordering experiment passed 128 equivalence comparisons and a focused release test. A saturated synthetic case with max=4096, again=4096 and fresh=12288 measured median 558.1 to 276.6 microseconds. Across four synthetic cases sized from queues observed during gameplay, median savings were at most 0.1 microseconds in one 4,000-pair run per case. The game remained open outside a capture.

The operator confirmed the same continuous boat route and the same visible rendering on W1-A and W1-B. Each 25-second PresentMon session registered one swapchain and no focus changes. Both launches used Series S, system D3D12 10.0.26100.10068, NVIDIA driver 32.0.16.2140, and frame generation off.

| Boat pass | Application displays | Intervals / seconds | Display intervals/s | Median / p95 / p99, ms | Calls eligible for W1 |
| --- | ---: | ---: | ---: | --- | ---: |
| A, original ordering | 306 | 305 / 24.352 | 12.52 | 69.98 / 130.03 / 395.62 | 0 / 632 |
| B, W1 | 286 | 285 / 24.662 | 11.56 | 75.12 / 134.99 / 482.40 | 0 / 592 |

Both passes used the ordinary ordering path for every observed call. The frame-time difference provides no estimate of the fast path's effect. W1 stays outside the integration on the evidence from this route. Other scenes remain unmeasured.

The G1 port is an isolated correctness candidate based on d12eb1b. The original same-list failure reproduced on RTX 5060 Ti and WARP. The port passed four synthetic tests in each adapter/validation combination, including full GPU-based state tracking. These cover both format families, restoration of four root arguments with RTV identity, and immutable depth SRV descriptors through rollover.

The operator reported no new visible lighting, water, or object defects on the same boat route in G1. That separate capture recorded 432 Application displays and 431 intervals in 24.752 seconds, or 17.41 intervals/s. Median, p95 and p99 were 50.05, 65.05 and 186.94 ms. Repeated comparisons and a calibrated measure of instrumentation overhead are still pending. One run per variant cannot attribute the difference to G1. The exported tree includes the G1 port as experimental I4. W1 remains separate.

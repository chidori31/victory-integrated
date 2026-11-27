# Original engineering work: W1

## Status and purpose

| Item | State |
| --- | --- |
| Reference source | `d12eb1b23da4cad2f551a3dd49e82a87e564122a` |
| Candidate | W1: avoid unused texture-queue ordering work |
| Implementation | **NOT_IMPLEMENTED** |
| Correctness tests, microbenchmarks, gameplay A/B | **NOT_RUN** |

This is a proposed local engineering contribution, not a claim of worldwide novelty. Source inspection identified redundant work; profiling has not established its importance on the user's machine. This handoff environment has no `rustc`, and no patch, compilation, test pass, or measured improvement is represented here.

The target is `Due::ordered(max)` in [`crates/victory-gpu/src/descriptor/host.rs`](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/d12eb1b23da4cad2f551a3dd49e82a87e564122a/crates/victory-gpu/src/descriptor/host.rs), around line 1321 at the pinned revision. W1 changes selection bookkeeping, not texture contents, upload eligibility, memory synchronization, or rendering policy.

## Observed work and first implementation

The current function fully sorts `again` and `fresh` by descending write number, materializes all retry entries and their `Checked` metadata, adds fresh entries while space remains, and finally truncates the output. When `again.len() >= max`, no fresh entry can reach the output, yet the complete fresh vector is sorted. Retry output vectors also contain entries that will be discarded.

Implement only this first version:

1. For `max == 0`, return two empty vectors, preserving the function's own result contract without doing ordering work.
2. Otherwise, keep the existing **full sort of `again`**, with exactly the existing comparator and input order.
3. If `again.len() >= max`, return only its first `max` `(slot, write)` entries and their corresponding `Option<Checked>` values. Do not sort `fresh` or materialize the unused retry suffix.
4. Otherwise, execute the original remaining algorithm unchanged, including the fresh sort and newest/oldest alternation.

Do not introduce partial selection, priority changes, a persistent index, version counters, another cache, or background workers. Sorting is already outside the queue lock; moving it outside the lock is not new work. Keep this candidate separate from shader and PSO changes.

## Measurement gate

Before implementation, measure the actual call distribution: `max`, `again.len()`, `fresh.len()`, calls per frame, fast-path eligibility, and time inside `Due::ordered` itself. Separate that scope from `due_and_census`, lock acquisition, upload work, and the surrounding texture pass. Elapsed time includes possible descheduling; use synchronous profiling evidence when attributing CPU cost.

The ordinary caller in `draw.rs`, `State::heap_textures`, requests 4096 entries; baking requests 65536. Total queued textures is **not** the retry count. Existing aggregate timing around queue preparation includes more than ordering and cannot establish W1's benefit alone.

Proceed only if eligible calls and avoidable ordering/materialization cost are significant on a measured critical path. The reported 32.7 ms preparation, 12.8 ms copy-back, and differing bank/boat draw counts are not that evidence. Do not add overlapping timings or call W1 a GPU/FPS fix.

## Exact correctness oracle

Keep the original pure algorithm as a test-only reference. Give reference and candidate identical independent inputs. Compare the complete ordered `(slot, write)` vector and the complete parallel `Option<Checked>` vector for exact equality, including length and metadata alignment. Set equality is insufficient.

Cover these boundaries and mixtures:

- `max = 0, 1, 4096, 65536`.
- Retry counts `max - 1` where valid, `max`, and `max + 1`; also empty and much larger inputs.
- Empty fresh input, one fresh entry, large fresh input, fresh-only input, and mixed retry/fresh input.
- Already sorted, reversed, and shuffled inputs; identical write keys on both sides of the cutoff, with distinct slot IDs and metadata.
- Both `None` and distinctive `Some(Checked)` payloads, including repeated slot IDs associated with different writes.

Preserving the full retry sort preserves its existing tie behavior for the same input; do not add a tie-breaker. The unchanged ordinary path must preserve every fresh entry's position and its `None` metadata. Queue mutation, stale-write rejection, hold/release, recheck, backoff, and census behavior remain untouched.

The performance red/green oracle is separate: for a retry-filled output, the baseline sorts fresh entries and materializes excess retries; W1 must perform zero fresh-sort comparisons and materialize only the selected output prefix. Correctness equivalence alone does not prove a speedup.

## Representative microbenchmark

Use captured size distributions when available. Initial synthetic cases may include 4095/4096/4097 retries with 20000 fresh entries at `max=4096`; 20000 retries plus 20000 fresh entries; fresh-only input; empty input; and baking-size requests with fewer than 65536 retries. These are illustrative workloads, not claimed game observations.

Construct or clone inputs outside the measured interval, consume outputs, and compare equivalent optimized builds on the same Windows machine. Alternate baseline/candidate measurements after warm-up. Bound the first exercise to three batches per case and approximately one minute of measured work. Report time per call, allocation/materialization counts, input sizes, and ordinary-path overhead. Preserve raw results; do not extrapolate a microbenchmark ratio into FPS.

## Gameplay A/B and stop conditions

Use the existing bank views and boat route. Keep the pinned source, effective settings, save, focus, frame cap, FG-off state, lighting approximation, and WATER_LIGHT policy fixed. Prefer one executable/path with an opt-in W1 switch resolved once, so the original path remains available without a new shader or driver-cache experiment. Label each run's cache state and wait for preceding writers to exit.

Capture matched windows with frame/QPC correlation, ordering measurements, PresentMon, and available validated CPU/GPU traces. Confirm equivalent draw/dispatch behavior, texture service behavior, and visible surfaces, water, foam, highlights, and shoreline streaming. Repeat the matched A/B once; investigate further only to resolve a specific remaining ambiguity.

Reject W1 on any ordering/metadata mismatch, rendering regression, or material ordinary-path regression. If savings are negligible or absent from the critical path, record the negative result and stop expanding this candidate. Promotion requires measured benefit and preserved behavior; implementation remains experimental until then.

PSO prewarming is a separate possible investigation only after exact keys, first-use deadlines, and corresponding waits are identified. It is not part of W1's explanation or acceptance criteria.

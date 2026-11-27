# Next memory experiment: W2

## Status and evidence boundary

Reference source: `d12eb1b23da4cad2f551a3dd49e82a87e564122a`.

Pinned source references: [submission and batch handling](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/d12eb1b23da4cad2f551a3dd49e82a87e564122a/crates/victory-gpu/src/host.rs), [write-watch journal](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/d12eb1b23da4cad2f551a3dd49e82a87e564122a/crates/victory-gpu/src/watch.rs), and [shadow memory](https://github.com/trustno1-coder/VIctory-NVIDIA/blob/d12eb1b23da4cad2f551a3dd49e82a87e564122a/crates/victory-gpu/src/shadow.rs).

**W2 implementation: NOT_IMPLEMENTED. W2 measurements and validation: NOT_RUN.** This document records source inspection and a proposed experiment; it supplies no production patch or measured gain.

The supplied reports reject W1 for the measured boat route: its condition occurred in zero of 1224 calls. G1 has targeted correctness results and one boat run, not a controlled performance result or a completed workspace gate. Existing traces place submission work near relay/copy-back work during long display intervals, but do not establish the dependency delaying the next submit. Preparation and copy-back aggregates can overlap and must not be added.

W2 asks one narrow question: does a retry unnecessarily reconstruct an unchanged description of the current submission's refresh ranges?

## Actual call and completion order

In `crates/victory-gpu/src/queue/behind.rs`, asynchronous work follows `Lane::serve → step → Job::go`. Joined jobs call `Host::execute_parts` in `host.rs`, which may split work at `card_steps::cut_for`, then calls `send_late → submit`. Queue entries, guest submissions, joined parts, and host submissions are different units.

`Host::submit` acquires the submission mutex, performs preliminary work and possible flight waits, assigns `this_submission`, and calls `Batch::copy_spans(runs)`. This builds min/max refresh spans per `Arc<Shadow>`, in first-seen order. The resulting ranges feed `watch::ask_once`; the initial stale check uses `Batch::stale_under_flights`.

When stale ranges exist, `Host::settle_stale` waits for their pending writers to clear. Under `relay_exact` with active card steps, it then repeats `ask_once` and the stale check, up to three times, before the existing full-settle fallback. Refresh/deferred steps, the final flush, `ask_once_end`, snapshots, and GPU submission follow.

Separately, `relay_worker → Host::relay_land` waits for the relevant GPU fence, fetches and merges results, then calls `Shadow::copy_back_done` for each flight. Ordered readbacks, writes, and signals follow; progress and line state are updated and waiters notified. **GPU fence completion is not copy-back completion.** A range declared by two flights remains protected until both finish their required landing work.

## Concrete redundant work and proposed change

Files/functions:

- `host.rs`: `Batch::copy_spans`, `Batch::stale_under_flights`, free `stale_under_flights`, `stale_of`, `Host::settle_stale`.
- `shadow.rs`: `writes_pending`, `writes_pending_in`, `merge_under_writes`, `copy_back_done`, `update`.
- `watch.rs`: `ask_once`, `ask_rest`, `writes`, `wrote`, `landed_beside`.

The initial check uses `Batch::spans`, but each retry calls free `stale_under_flights(runs)`. That function rescans every `Step::Refresh`, allocates another span collection and lookup map, and reconstructs min/max ranges. The complete structural plan already exists in the batch.

If profiling justifies implementation, reuse that immutable plan during retries. Re-evaluate `writes_pending()` for every attempt, then invoke the existing stale/merge logic in the existing first-seen order. Pass the complete plan, not the initially stale subset: landing can change what remains pending and what memory must be reconsidered.

Limit W2 to this structural reuse. Preserve fresh `ask_once`, actual range waits, retry count, merge budgets, refresh behavior, and the full-settle fallback. Do not skip GPU writes, copy-back, watch queries, alias handling, or remap handling. Do not redesign the memory manager.

## Why fresh checks remain mandatory

Copy-back changes title memory, including memory visible through aliases. Consequently, an old watch result is not interchangeable with the post-landing result. Pending-writer membership also changes independently of the immutable refresh plan.

`stale_of` is not a pure predicate: with `late_exact`, it calls `Shadow::merge_under_writes`, changes data, and consumes a shared `runs_left` budget in span order. **Never execute the old and candidate stale checks consecutively on live state as an equivalence oracle.** The second execution would observe effects of the first.

Unchanged-refresh avoidance already exists through `Shadow::nothing_new`; `watch::writes` can answer from the retained journal. Do not describe every refresh as a fresh kernel write-watch call.

## IDs and timing needed for correlation

Record existing identities without conflating them:

| Identity | Meaning |
| --- | --- |
| `this_submission`, `Sent.number`, `Flight.number` | Host submission identity |
| `Flight.fence`, `*submitted` | Native host-fence value |
| `Shadow::id()` plus range | Copy identity and affected bytes; address alone is insufficient |
| Queue `Entry.number` | Scheduler identity, potentially unfolded/joined |
| `ASKED` / `ahead_asked` | Journal versions, not kernel-call counts |

Existing timeline spans and `LATE_STATS[WHY_STALE]`, `LATE_WAITED[WHY_STALE]`, `SPLIT`, `FLUSHES`, `COPY_BACK`, and diagnostic watch counters provide starting points. Many are aggregates; they do not already identify every blocking flight. Retain frame IDs, QPC boundaries, and the native-fence/landing distinction. Distinguish upstream queue barriers, submission-mutex waiting, GPU execution, and relay completion before assigning a cause.

### O1 diagnostic gate

In this base, diagnostic `lock = started - called` is calculated after flight waits, heap work, and sweep; `SPLIT[11]` also includes post-acquisition work. Neither is a trustworthy mutex-wait measurement. If that fact is needed, add a timestamp immediately after lock acquisition as a separate minimal diagnostic correction, or omit the claim. Keep O1 out of the W2 performance diff.

## Bounded profile and validation

Use one existing 20–30-second problem-route window, with unchanged executable/settings, save, cache-state label, and focus. Reuse existing capture/timeline machinery; add only narrowly necessary IDs or phase counters at existing markers. Do not build another profiler.

Count W2-eligible retries throughout the window. Examine at most three long intervals and three comparable normal intervals inside verified common capture coverage. Separately measure actual relay wait, repeated `ask_once`, structural span reconstruction, and dynamic stale/merge work. Record refresh-step and unique-shadow counts. `EventsLost=0` alone does not reconcile incomplete offline/live PresentMon coverage.

Before mutation-based testing, compare pure structural plans: exact shadow identity, min/max span, and first-seen order for repeated, overlapping, disjoint, and aliased refreshes. Compare against the original plan builder with a fixed pending state. Exercise pending membership changes between attempts, two flights sharing a range, remap/reuse, and the unchanged fallback. Use independent test executions for stateful merge/readback validation.

Only after those gates, run matched gameplay A/B with the same diagnostics and verify visible output, draw/dispatch behavior, and memory visibility. Reject or stop if retries do not occur, reconstruction cost is negligible, waiting/merge/kernel work dominates, plans differ, or correctness regresses. A faster plan builder alone does not establish higher FPS; report a negative result without broadening W2.

# Export attempt lifecycle

Issue #272 adds an attempt cohort, not a second source of export success counts.
The initiating surface owns the attempt until pipeline completion or download
handoff. A handoff does not prove that the operating system saved the file.

## 4.0: four questions

The 4.0 editor keeps the 3.x event names, so each query runs across both; `app_version` tells them apart. `distribution` splits npm installs from the hosted editor. Never add the two up, nor the Desktop app's opens (`launch_host = 'desktop'`): one person can be in several. An id is an installation or a browser, not a verified person.

What changed in 4.0: `craft:first_edit` has `definition_version` 3 (a hand change of the document, an agent's is left out). `studio:refused` names the 4.0 actions. `agent:turn_*` ended with the built-in agent; agents are counted with `agent:tools_used`. `$pageview` and `studio:ready` of automated browsers are not sent. Hosted visitors with Do Not Track are not counted. `cli:launched` counts starts and not people: automated starts of 3.3.7 on Windows inflated it in December 2026.

Three counts read low, never high. A click counts as dead only when nothing on the page changed for half a second. A hand edit made while an agent's `scene_control` runs is taken for the agent's. Scene commands that finish at the same moment can overwrite each other's count.

### 1. How many people, how often and how long

```sql
SELECT toStartOfWeek(timestamp) AS week, properties.distribution AS dist,
  uniqIf(distinct_id, event = 'studio:ready') AS editor_users,
  uniqIf(distinct_id, event = 'agent:tools_used') AS agent_users,
  uniqIf(distinct_id, event = 'install:first_launch') AS new_installs,
  uniqIf(properties.session_id, event IN ('app:session_ended', 'app:session_checkpoint') AND properties.engaged_bucket IN ('5-15m', '15-30m', 'gte30m')) AS sessions_5m_plus
FROM events
WHERE timestamp > now() - INTERVAL 56 DAY AND event IN ('studio:ready', 'agent:tools_used', 'install:first_launch', 'app:session_ended', 'app:session_checkpoint')
  AND ifNull(toString(properties.internal_qa), 'false') != 'true' AND ifNull(toString(properties.launch_host), 'none') != 'desktop'
GROUP BY week, dist ORDER BY week, dist
```

Downloads are not here: they come from `https://api.npmjs.org/downloads/range/last-month/cozyclay` and include bots and reinstalls.

### 2. Where they stop

```sql
SELECT splitByChar('.', ifNull(toString(properties.app_version), '0'))[1] AS major, properties.distribution AS dist,
  uniqIf(distinct_id, event = 'studio:ready') AS opened, uniqIf(distinct_id, event = 'craft:first_edit') AS edited,
  uniqIf(distinct_id, event = 'export:attempt_started') AS tried_export, uniqIf(distinct_id, event = 'export:saved') AS exported
FROM events
WHERE timestamp > now() - INTERVAL 30 DAY AND event IN ('studio:ready', 'craft:first_edit', 'export:attempt_started', 'export:saved')
  AND ifNull(toString(properties.internal_qa), 'false') != 'true'
GROUP BY major, dist ORDER BY major, dist
```

### 3. What breaks

```sql
SELECT event, coalesce(toString(properties.where), toString(properties.kind), toString(properties.reason), toString(properties.failure_code), toString(properties.phase), '') AS detail,
  toString(properties.app_version) AS version, count() AS times, uniq(distinct_id) AS users
FROM events
WHERE timestamp > now() - INTERVAL 14 DAY AND ifNull(toString(properties.internal_qa), 'false') != 'true'
  AND (event IN ('app:render_crash', 'app:gl_lost', 'project:save_failed', 'export:attempt_failed', 'scene:source_failed') OR (event = 'app:error' AND properties.error_source = 'app'))
GROUP BY event, detail, version ORDER BY users DESC LIMIT 40
```

### 4. What costs them time

```sql
SELECT event, toString(properties.origin) AS origin, coalesce(toString(properties.command), toString(properties.control), toString(properties.kind), '') AS what,
  coalesce(toString(properties.code), toString(properties.reason), '') AS why, count() AS times, uniq(distinct_id) AS users
FROM events
WHERE timestamp > now() - INTERVAL 14 DAY AND event IN ('studio:refused', 'edit:undone', 'ui:rage_click', 'ui:dead_click')
  AND ifNull(toString(properties.internal_qa), 'false') != 'true'
GROUP BY event, origin, what, why ORDER BY users DESC LIMIT 40
```

```sql
SELECT toString(properties.client) AS client, uniq(distinct_id) AS users, sum(toFloat(properties.calls)) AS calls,
  round(100 * sum(toFloat(ifNull(properties.failed, 0))) / sum(toFloat(properties.calls)), 1) AS failed_pct,
  sum(toFloat(ifNull(properties.fail_stale, 0))) AS stale, sum(toFloat(ifNull(properties.fail_no_match, 0))) AS no_match,
  sum(toFloat(ifNull(properties.fail_rejected, 0))) AS rejected, sum(toFloat(ifNull(properties.fail_refused, 0))) AS refused,
  round(100 * sum(toFloat(ifNull(properties.steps_unchanged, 0))) / nullIf(sum(toFloat(ifNull(properties.steps, 0))), 0), 1) AS wasted_steps_pct
FROM events
WHERE timestamp > now() - INTERVAL 14 DAY AND event = 'agent:tools_used' AND ifNull(toString(properties.internal_qa), 'false') != 'true'
GROUP BY client ORDER BY users DESC
```

## Event contract

| Event | Properties |
| --- | --- |
| `export:attempt_started` | `attempt_id`, `export_kind`, `format`, `surface`, `is_retry`, `retry_of` (retries only), `objects` |
| `export:attempt_succeeded` | Started properties plus `duration_bucket` |
| `export:attempt_failed` | Started properties plus `duration_bucket`, `failure_code`, `stage`, `progress` |
| `export:attempt_cancelled` | Started properties plus `duration_bucket`, `failure_code=aborted`, `stage`, `progress` |
| `export:saved` | `method`, `reason` (one per saved file; not part of an attempt) |
| `export:menu_opened` | `surface`, `webcodecs`, `shots` (one per Export flyout open; not part of an attempt; rows from older builds also carry `mode`) |

- `attempt_id`: fresh random 32-character lowercase hexadecimal value, held only
  by that attempt. It is not persisted or derived from an installation, filename,
  URL, path, prompt, scene content or message/request identifier.
- `export_kind`: `video`, `depth_video`, `frame`, `keyframe_pack`,
  `storyboard`, `render_pass`, `otio`, `ai_reference`. Rows from older builds can also hold
  `contact_sheet`, `panel_pack`, `animatic`, `animation_project` and
  `workflow_send` (no exporter has sent it for several releases; from
  3.3.7 the allowlist no longer accepts it).
  `storyboard` (the shot-grid PNG), `render_pass` (depth + normal PNGs) and `otio`
  (OpenTimelineIO timeline) arrived with the analytics hygiene release; before
  it those exports emitted no attempt at all, so their earlier rows are
  **unknown, not 0**.
- `format`: `mp4` for video/depth video, `png` for frames, the shot-grid PNG and
  render passes, `zip` for packs, `cclayproject` (older rows only; not
  accepted from 3.3.7), `otio` for an OpenTimelineIO file.
- `objects` is sent only when the exporter passes a scene object count: the
  keyframe pack attempts (Studio and the Workflow scene node) pass none, so
  their rows have no `objects`.
- `surface`: `studio`, `workflow`, `embed`; this identifies the initiator, not
  the renderer. Workflow owns its iframe request through its own download
  handoff. The iframe's pack and nested MP4 do not emit separate attempts.
  A direct embed pack request is owned by `embed`.
- `duration_bucket`: elapsed time from start, using `bucketMs`: `lt1s` (<1 s),
  `1-3s` ([1, 3) s), `3-10s` ([3, 10) s), `10-30s` ([10, 30) s),
  `gte30s` (>=30 s). Terminal events only.
- `failure_code`: `unsupported_codec` (WebCodecs/H.264 unavailable),
  `encode_failed` (encoder or MP4 mux failure), `render_failed` (capture/renderer
  failure), `aborted` (actual abort), `unknown` (otherwise unclassified, including
  a Workflow response timeout). Raw error messages are never analytics values.
  Codes survive the iframe boundary independently of the user-facing message.
- `is_retry`: boolean, `true` when the attempt retries an earlier attempt.
  `retry_of`: that earlier attempt's 32-hex `attempt_id`, present only when
  `is_retry` is `true`. Join it to `attempt_id` to follow a retry chain.
- `objects`: scene object count bucket at start: `0`, `1-3`, `4-10`, `gte11`.
- `stage` (failed/cancelled only): where the export stopped: `preparing`,
  `encoding`, `finalizing`, `handoff`.
- `progress` (failed/cancelled only): percent complete when it stopped, as a
  bucket: `0`, `1-25`, `26-50`, `51-75`, `76-99`.

Terminal events copy the start properties, so `is_retry`, `retry_of` and
`objects` are on every `export:attempt_*` event of an attempt.

`export:saved` reports how each exported file reached disk, one event per saved
file, without a file name or path:

- `method`: `workspace` (written into the user-chosen export folder) or
  `download` (browser download).
- `reason`: `none`; `unsupported` (the browser has no folder API);
  `no_workspace` (no folder chosen); `permission` (folder permission denied);
  `write_failed` (the folder write failed and the file fell back to download).

It is not an attempt outcome: do not count it as a success or join it into the
lifecycle numerator. A multi-file export emits several.

`export:menu_opened` fires once each time the Export flyout opens, by click or
keyboard; reopening counts again and there is no session cap. `surface` is
`studio` or `embed`, `shots` the shot count bucket (`0`, `1-3`, `4-10`,
`gte11`; rows from older builds also carry a `mode`), and
`webcodecs` is `true` when the window has both `VideoEncoder` and `VideoFrame`.
That is a synchronous presence check, not `isConfigSupported`, so `true` does
not promise an MP4 export will encode. For menu -> attempt conversion, join
`export:menu_opened` to `export:attempt_started` by `distinct_id` and
`$session_id`, and split by `webcodecs`: a low rate with `webcodecs = false`
reads as "could not use it", a low rate after opening as "did not choose it",
and no `export:menu_opened` at all as "did not find it". Rows before this
event existed have no menu opens; do not read them as zero.

`track()` drops any event name outside the allowlist (`EVENT_PROPERTIES` in
`src/analytics.js`). Before the analytics hygiene release, unknown names were
sent with empty properties; such rows hold no data and can be ignored.

One frame download click is one attempt, including both A/B frames and an
optional palette sidecar. One "all shots" pack click is one attempt; if a later
shot fails after an earlier handoff, the attempt fails. Internal clip encoding
is never a video attempt. The video stop action aborts the existing attempt,
not a new attempt. There is no synthetic cancellation for page closure, a
response timeout or a missing event. Exports without an abort path do not invent
a cancel action.

Each attempt emits at most one terminal event. Analytics is best effort: SDK,
clock or randomness failure cannot stop the export. Reloads, tab closure,
opt-out, blocked delivery or process termination can leave unresolved starts or
orphan terminals. No recovery event is invented. QA helpers that invoke a
top-level export use pipeline completion; the raw `__exportOffscreen` test seam
is an internal encoder probe and the `exportKeyframePack` QA seam is a reference
export without the download; neither is a user attempt.
Exclude keyframe_pack rows from that seam before this change by their shape: no
`objects`, `surface` studio, up to several starts per second from one id.

### Compatibility mapping

Existing events retain their original trigger and properties:

| Legacy event | Lifecycle mapping |
| --- | --- |
| `export:video_succeeded {format: "mp4"}` | Successful top-level Studio video path (or the same path invoked in an embed); not depth video or a pack's internal clip |
| `export:blocking_frame_succeeded {format: "png"}` | One successful frame download click, including A/B |
| `export:keyframe_pack {entries, source: "workflow"}` | Successful Workflow pack download; `entries` is a nonnegative numeric file count |

These are compatibility signals, **not additional attempts or successes**.
Use only `export:attempt_*` for new reliability queries. Do not sum or union
legacy successes into the lifecycle numerator. Existing `feature:used` behavior
is unchanged.

## Seven-day attempt rate and success rate

Run this HogQL query in PostHog SQL insights. It groups by the initiating
`export_kind` and `surface`, deduplicates repeated deliveries by attempt ID,
and reports unresolved and contradictory outcomes separately.

`attempts_per_day` measures attempt frequency, while `success_rate_pct` measures
successful attempts / all started attempts. They answer different questions;
neither alone measures whether a visitor discovered the Export menu.

```sql
WITH per_attempt AS (
    SELECT
        properties.attempt_id AS attempt_id,
        any(properties.export_kind) AS export_kind,
        any(properties.surface) AS surface,
        minIf(timestamp, event = 'export:attempt_started') AS started_at,
        countIf(event = 'export:attempt_started') AS start_deliveries,
        max(event = 'export:attempt_succeeded') AS succeeded,
        max(event = 'export:attempt_failed') AS failed,
        max(event = 'export:attempt_cancelled') AS cancelled
    FROM events
    WHERE timestamp >= now() - INTERVAL 7 DAY
      AND timestamp < now()
      AND event IN (
          'export:attempt_started', 'export:attempt_succeeded',
          'export:attempt_failed', 'export:attempt_cancelled'
      )
      AND notEmpty(properties.attempt_id)
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
    GROUP BY attempt_id
), cohort AS (
    SELECT *, succeeded + failed + cancelled AS terminal_kinds
    FROM per_attempt
    WHERE start_deliveries > 0
      AND started_at >= now() - INTERVAL 7 DAY
)
SELECT
    export_kind,
    surface,
    count() AS attempts,
    round(count() / 7.0, 2) AS attempts_per_day,
    countIf(terminal_kinds = 1 AND succeeded = 1) AS successes,
    countIf(terminal_kinds = 1 AND failed = 1) AS failures,
    countIf(terminal_kinds = 1 AND cancelled = 1) AS cancellations,
    countIf(terminal_kinds = 0) AS unresolved,
    countIf(terminal_kinds > 1) AS conflicting_outcomes,
    round(100.0 * countIf(terminal_kinds = 1 AND succeeded = 1)
        / count(), 2) AS success_rate_pct,
    round(100.0 * countIf(terminal_kinds = 1 AND succeeded = 1)
        / nullIf(countIf(terminal_kinds = 1), 0), 2) AS resolved_success_rate_pct
FROM cohort
GROUP BY export_kind, surface
ORDER BY export_kind, surface
```

The seven-day cohort includes in-flight attempts at its right edge. Inspect
`unresolved` alongside the rate; it is not an inferred failure count. To compare
settled cohorts, replace the cohort's start bounds with a fixed interval ending
before the observation time, retain terminal events through the observation
time, and divide `attempts_per_day` by that interval's length. The resolved-only
rate is diagnostic and can be biased by missing terminal delivery.

For delivery diagnostics, reuse `per_attempt` and count groups with
`start_deliveries = 0`: these are orphan terminal IDs in the observation window,
not additional attempts. A start before the window can explain an orphan.
`conflicting_outcomes` should remain zero and indicates instrumentation or
ingestion trouble if it does not.

The query applies the explicitly marked internal-QA exclusion from issue #270
to every source event. Do not infer QA traffic
from names, paths, browser strings or these ephemeral attempt IDs. Source
development and the browser QA script do not send production telemetry.

# First-edit funnel

## Definition version 2 (#922)

Builds from this release send `craft:first_edit` / `playground:first_edit`
with `definition_version = 2` and stop sending version 1.

- **Version 2** counts the user's own committed edits. Each one is a UI-origin
  command-bus receipt that changed the scene, classified by its command
  (`src/command-bus-telemetry.js`). Agent, MCP and undo/redo edits never
  count. A drag counts once, at its commit. The same receipts feed
  `app:session_ended.*_edit_bucket` and `agent:post_turn_edit`.
- One table (`src/command-bus-telemetry.js`) names the kind, and the same
  groups serve `edit:undone.kind` and `agent:post_turn_edit`:
  - `shot.addKey` is `camera_key_record` (camera).
  - Drawing or clearing a rail is `rail_edit` (camera). That includes a
    `shot.setCamera` patch naming a rail field; only key names are read.
  - Retiming or removing keys, and other camera-block changes, are `shot_edit`.
  - Capturing the viewing camera into the shot after an orbit or a fly is
    navigation, not an edit.
  - `asset.import` is `cutout_insert` or `object_insert` by its `placeAs`.
- **Affected: `app_version` 3.3.6 and 3.3.7 (#1472).** These builds counted
  the figure a new project gets by itself (#1431) as the user's edit. Its
  automatic `character.add` sent `craft:first_edit` with
  `edit_kind = object_insert` seconds after launch, with no input. Their
  version 2 first edits, their `object_insert` share and their
  `object_edit_bucket` over-count. Exclude those versions from first-edit
  rates, or report them apart. The rows are kept as sent. Later builds run
  the figure as an automatic command that never counts.
- **Version 1** diffed domain values. In the real Studio it missed every shot
  and camera edit (a domain-name mismatch), never saw object edits, and counted
  pose only from the drag preview. The `*_edit_bucket` values of those builds
  under-count the same way.
- **Never add the two versions together.** Split by `definition_version` and
  `app_version`. A v1 rate is not comparable with a v2 rate. The cohort
  queries B, C and D below are written for v1 rows. To run them on v2, change
  their `definition_version` literal to 2 (`= 2` / `= '2'`) and their
  `edit_v1_deployed_utc` to the v2 release time.

## First launch -> first edit -> exported frame

This PostHog SQL/HogQL query measures official npm installations, not editor
sessions. It deduplicates the session-scoped `craft:first_edit` event by
`distinct_id` and accepts only numeric `definition_version = 2`.
`playground:first_edit` and the legacy `*:first_action` events are excluded.

Set `cohort_start` to the actual version 2 rollout timestamp in UTC before
running the query. The timestamp below is an example, not a claimed release
time. Only complete seven-day cohorts enter the denominator. Each later
step must occur strictly after the preceding step and within seven days of
the first launch. Counts are unique installations; no install is counted
twice because it edited in several tabs or sessions.

```sql
WITH
    toDateTime('2026-09-15 00:00:00') AS cohort_start,
    launches AS (
        SELECT distinct_id, min(timestamp) AS launched_at
        FROM events
        WHERE event = 'install:first_launch'
          AND properties.distribution = 'npm'
          AND properties.origin_kind = 'local'
          AND JSONExtractRaw(properties, 'internal_qa') != 'true'
        GROUP BY distinct_id
        HAVING launched_at >= cohort_start
           AND launched_at < now() - INTERVAL 7 DAY
    ),
    edits AS (
        SELECT l.distinct_id, min(e.timestamp) AS edited_at
        FROM launches AS l
        INNER JOIN events AS e ON e.distinct_id = l.distinct_id
        WHERE e.event = 'craft:first_edit'
          AND e.properties.definition_version = 2
          AND e.properties.distribution = 'npm'
          AND e.properties.origin_kind = 'local'
          AND JSONExtractRaw(e.properties, 'internal_qa') != 'true'
          AND e.timestamp > l.launched_at
          AND e.timestamp < l.launched_at + INTERVAL 7 DAY
        GROUP BY l.distinct_id
    ),
    exports AS (
        SELECT l.distinct_id, min(e.timestamp) AS exported_at
        FROM launches AS l
        INNER JOIN edits AS d ON d.distinct_id = l.distinct_id
        INNER JOIN events AS e ON e.distinct_id = l.distinct_id
        WHERE e.event = 'export:blocking_frame_succeeded'
          AND e.properties.distribution = 'npm'
          AND e.properties.origin_kind = 'local'
          AND JSONExtractRaw(e.properties, 'internal_qa') != 'true'
          AND e.timestamp > d.edited_at
          AND e.timestamp < l.launched_at + INTERVAL 7 DAY
        GROUP BY l.distinct_id
    )
SELECT
    (SELECT count() FROM launches) AS first_launches,
    (SELECT count() FROM edits) AS first_edits_v2,
    (SELECT count() FROM exports) AS exported_after_edit_v2
```

The last step intentionally uses the existing successful-frame event; it
does not infer export success from an attempt or from activation. Compare
`first_edits_v2 / first_launches` only when the denominator is nonzero.
This is a first-week activation cohort, not lifetime adoption or a
measurement of all camera use. Older installations without a new
`install:first_launch` are deliberately outside this query.

For Playground analysis, start a separate ordered funnel at
`playground:opened`, then `playground:first_edit` filtered to
`definition_version = 2`, with PostHog's same-session restriction.
Do not use npm first launches as the denominator for hosted Playground
activity. The application's first-edit boundary is an App mount, whereas
PostHog's native session boundary may span multiple mounts.

# Motion generation intent (removed)

The 2.x motion-generation funnel (`motion:generate_requested`,
`motion:preflight_*`, `motion:job_*`, `motion:result_applied`), the
`fal_motion_open` feature name and `sample:played` have no emitter in 3.0.
They left the allowlist on 2026-10-25, so builds from that release can never
send them. Historical rows stay in PostHog; their funnel queries were removed
with the events. Do not join old `motion:*` rows into new 3.0 metrics.

# External cohort baseline (issue #270)

This section is the definitive **external-cohort baseline** for #270. The #272
export contract and #269 first-edit/frame example above remain historical
references; use the fixed-boundary queries below, not their rolling `now()`
windows, for this baseline. These are read-only HogQL `SELECT` queries for
PostHog SQL insights. They do not change dashboards, settings, people or events.
No production PostHog query was executed to establish this document.

## Population, identity and time contract

- Exclude an **event** only when `properties.internal_qa` is JSON boolean
  `true`. Explicit boolean `false` and absent markers stay included, including
  localhost traffic. This is not a retrospective person-level blacklist:
  unmarked events before a user enables the marker remain eligible. Unexpected
  marker types stay included and are visible in query D; string `"true"` is not
  the declared boolean marker. Runtime #270 declares boolean `internal_qa` on
  every regular event and session-end beacon, defaulting to `false`. CLI
  `internalQa` is enabled only by explicit true state. Hosted
  `/app/?internal_qa=1` or `0` persists `cozyclay.internalQa` for that origin;
  npm ignores this URL control. None of these controls overrides consent,
  opt-out, DNT or build/distribution policy.
- All queries use `JSONExtractRaw(properties, 'internal_qa') != 'true'` for that
  type-exact exclusion. JSON extraction returns the unquoted token `true` for
  boolean true, `false` for false, and an empty string for an absent key.
  Likewise, `JSONExtractRaw(properties, 'definition_version') = '1'` means
  **numeric** `definition_version = 1`; the string `"1"` has raw JSON `"1"`
  and is not accepted. Do not replace this with a string-property comparison,
  `toInt`, or another coercion that turns malformed string versions into v1.
- External local app means declared `distribution = 'npm'` **and**
  `origin_kind = 'local'`. Hosted means declared `distribution = 'hosted'`
  **and** `origin_kind = 'hosted'`. Missing or contradictory classifications
  are coverage gaps, not inferred local or hosted users. `install_kind` and
  `app_version` are coverage dimensions, not identity keys or exclusion rules.
  Never infer internal status from hostname, country, port or `clone`.
- A "user" here is one exact event `distinct_id`, not a person. The CLI's
  `takeRuntimeTelemetryConfig` already persists a random `installationId` in
  the CLI state file; npm's memory-only PostHog SDK is bootstrapped with that
  ID and `isIdentifiedID: false`. This predates #270; #270 verifies and locks
  that identity contract rather than inventing a second ID. Normal restarts
  and different ports sharing that state file therefore deduplicate by
  `DISTINCT distinct_id`. Do not
  concatenate a port/session into the key, use person IDs, call `identify`, or
  merge unrelated IDs using browser, device, IP, geography or other inference.
  Separate state files/devices and hosted browser IDs stay separate. Clearing
  state resets identity. CLI telemetry off clears the ID but retains the
  first-launch receipt: re-enabling creates a new ID **without** another
  `install:first_launch`. That ID can enter A/C but lacks B's denominator.
  State-file copying is unsupported, not cross-device matching; shared/copied
  state cannot distinguish different humans.
- Every block is independently runnable. **Edit its UTC constants before use**;
  the dates below are illustrative, not actual deployment dates or baseline
  results. `observation_start_utc` is the available observation lower bound;
  `observation_end_utc` is the fixed exclusive event-time cutoff, never `now()`.
  `runtime_deployed_utc` is the applicable #270 marker/schema release boundary;
  `edit_v1_deployed_utc` and `export_deployed_utc` are the #269/#272 contract
  rollout boundaries. Where hosted/npm rollouts differ, use the latest
  applicable boundary across the populations reported in that run and record
  both releases. This deliberately chooses a common fully deployed window.
  A rollout timestamp does not upgrade events from older clients; query D must
  accompany rates.
- `cohort_start_utc` and `cohort_end_utc` bound **whole cohort weeks**. Set them
  to Monday 00:00 KST (Sunday 15:00 UTC), with an exclusive end. KST is
  `Asia/Seoul`, UTC+09:00, with no daylight-saving changes. The queries derive
  Monday using `toStartOfWeek(toTimeZone(timestamp, 'Asia/Seoul'), 1)` and
  convert that date to an explicit KST midnight instant. They require the
  entire week to fall after observation/deployment starts and before the
  observation cutoff; a midweek deployment never contributes a partial week.
  `week_start_kst` is Monday; the included Sunday is six calendar days later.
- All event windows are `[start, end)`. Funnel steps use strictly increasing
  timestamps; equal timestamps cannot establish order and do not convert.
  Query B observes each launch for seven elapsed days and excludes whole
  launch weeks until every member's seven-day horizon is observable. Query C
  excludes a cohort until the **whole next KST week** is observable. An absent
  row is no eligible cohort, not zero conversion; a zero denominator yields
  SQL `NULL`, not 0%. No `LEFT JOIN`/nullable right-side counts are used: HogQL's
  ClickHouse joins may supply default zero/empty values for unmatched rows.

## Why sample loading is not own-project retention

The actual call paths do not provide an own-project-reopen event contract:

- `src/domains/scenes.js::applyProject` calls `openScene` and unconditionally emits
  `project:opened {age_bucket}`. `openProject` (file picker),
  `openProjectByHandle` (recents/folder), and `restoreStoredProject` (automatic
  stored-handle restore when permission is granted, or an explicit restore
  offer) all call it. A file open is not proof of ownership or of a prior save
  by this anonymous ID; no project identifier links those events.
- `openStarterScene` **also** calls `applyProject`, replacing `savedAt` with
  `null`, then emits `scene:loaded` with `scene_source` `starter` or `launch`
  (`tutorial` on events from before the camera tutorial was removed). The
  launch effect handles `?scene=...`. Thus automatic/sample
  loading can emit `project:opened`; its age falls back to the current time.
  Neither a young nor an old `age_bucket` proves an own-project reopen.
- `openScene` emits `scene:loaded {scene_source: 'local'}` for a project file
  passed through `applyProject`. Scene selection, creation, duplication and
  replacement also use it. Builds before issue #1415 sent **two** scene-loaded
  events for a starter (`local`, then its starter or launch source); do not
  subtract or pair them by loose timestamps to infer ownership.
- Hosted Playground startup is different: `src/main.jsx::boot` fetches and
  stashes its bundled preset before mounting; `src/stage-startup-defaults.js::loadSceneStartup`
  consumes it without reading saved local scenes and without `applyProject`.
  Its automatic initial preset is not a project reopen. Normal cached scene
  startup likewise need not emit `project:opened`.
- `src/semantic-edit.js::createFirstEditTracker` (removed in #956; version 2 counts
  bus receipts, `src/command-bus-telemetry.js`) emitted numeric version 1 once
  per App mount per surface, only for a successful authored before/after
  change. Passive load, restore, seeding, navigation, no-ops and history replay
  are excluded. Scene/project switches do not reset the tracker.

Accordingly, C measures **return to an observed v1 edit**, not own-project
reopen. A continuously mounted editor that already emitted its first edit can
edit on another day/week without a new event: these edit-based counts are a
lower-bound proxy for all editing, not comprehensive edit-day telemetry.
An own-project-reopen retention metric is unavailable from the current schema.

## A. Weekly external local-app vs hosted users and 2+-active-day users

An active day is a KST day containing `app:session_started` for npm/local or
`$pageview` for hosted. This is an observed launch/visit day, **not an edit day**.
It deliberately excludes session-end beacons (a midnight unload alone must not
create a second active day), automatic scene events and passive background
signals. Hosted pageviews include instrumented hosted surfaces, not just
Playground; do not describe them as installations or Playground editors.

For each population/week, `active_users` is the denominator: distinct IDs with
at least one active day. `two_plus_active_day_users / active_users` is the
2+-day rate. Multiple sessions/ports on one day are still one day, and one ID
is still one user. Populations are reported separately, never identity-merged.

```sql
WITH
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS observation_start_utc,
    toDateTime64('2026-09-13 15:00:00', 3, 'UTC') AS observation_end_utc,
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS runtime_deployed_utc,
    toDateTime64('2026-08-02 15:00:00', 3, 'UTC') AS cohort_start_utc,
    toDateTime64('2026-09-13 15:00:00', 3, 'UTC') AS cohort_end_utc,
    activity AS (
        SELECT
            distinct_id,
            if(properties.distribution = 'npm', 'local_app', 'hosted') AS population,
            toStartOfDay(timestamp, 'Asia/Seoul') AS active_day_kst,
            toStartOfWeek(toTimeZone(timestamp, 'Asia/Seoul'), 1) AS week_start_kst
        FROM events
        WHERE timestamp >= observation_start_utc
          AND timestamp < observation_end_utc
          AND JSONExtractRaw(properties, 'internal_qa') != 'true'
          AND (
              (event = 'app:session_started'
               AND properties.distribution = 'npm' AND properties.origin_kind = 'local')
              OR (event = '$pageview'
                  AND properties.distribution = 'hosted' AND properties.origin_kind = 'hosted')
          )
    ), dated AS (
        SELECT *, toDateTime64(toString(week_start_kst), 3, 'Asia/Seoul') AS week_at
        FROM activity
    ), per_user_week AS (
        SELECT d.population, d.week_start_kst, d.distinct_id,
               uniqExact(d.active_day_kst) AS active_days
        FROM dated AS d
        WHERE d.week_at >= observation_start_utc
          AND d.week_at >= runtime_deployed_utc
          AND d.week_at >= cohort_start_utc
          AND d.week_at + INTERVAL 7 DAY <= cohort_end_utc
          AND d.week_at + INTERVAL 7 DAY <= observation_end_utc
        GROUP BY d.population, d.week_start_kst, d.distinct_id
    )
SELECT
    population, week_start_kst,
    count() AS active_users,
    countIf(active_days >= 2) AS two_plus_active_day_users,
    round(100.0 * countIf(active_days >= 2) / nullIf(count(), 0), 2) AS two_day_rate_pct
FROM per_user_week
GROUP BY population, week_start_kst
ORDER BY week_start_kst, population
```

## B. First launch -> first edit v1 -> successful video within seven days

The denominator is npm/local distinct IDs whose **earliest observed eligible
`install:first_launch` in all retained history** belongs to a mature cohort
week. The history minimum is taken **before** cohort/rollout filtering, so an
old installation with a later duplicated first-launch event cannot become a
new installation. Retention truncation can hide an earlier launch: record the
retained-history floor in the baseline and label this "first observed launch",
not lifetime first install. Users without a first-launch event are not silently
added from their first edit or first session.

The ordered steps are launch < numeric-v1 `craft:first_edit` < video attempt
start < successful terminal, all later steps before launch + 7 days. Starts
and terminals match exact `(distinct_id, attempt_id, surface)`, and both sides
require `export_kind = 'video'` and `format = 'mp4'`. Repeated deliveries reduce
to their earliest timestamp in retained history, before ordering is checked.
A terminal with no matching start, a success before its start, and an attempt
with any failed/cancelled terminal through the observation cutoff do not count
as success. `success_deliveries > 0` guards `minIf`'s default timestamp.

This is a **user conversion funnel**, not the #272 attempt-level reliability
rate. Success means pipeline completion/download handoff, not an OS save.
`depth_video`, frames, packs, their internal clips, and all legacy export
successes are excluded. Nothing unions `export:video_succeeded` or
`export:blocking_frame_succeeded` into the numerator.

```sql
WITH
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS observation_start_utc,
    toDateTime64('2026-09-13 15:00:00', 3, 'UTC') AS observation_end_utc,
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS runtime_deployed_utc,
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS edit_v1_deployed_utc,
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS export_deployed_utc,
    toDateTime64('2026-08-02 15:00:00', 3, 'UTC') AS cohort_start_utc,
    toDateTime64('2026-09-13 15:00:00', 3, 'UTC') AS cohort_end_utc,
    local_history AS (
        SELECT distinct_id, timestamp, event, properties
        FROM events
        WHERE timestamp < observation_end_utc
          AND properties.distribution = 'npm'
          AND properties.origin_kind = 'local'
          AND JSONExtractRaw(properties, 'internal_qa') != 'true'
          AND event IN (
              'install:first_launch', 'craft:first_edit',
              'export:attempt_started', 'export:attempt_succeeded',
              'export:attempt_failed', 'export:attempt_cancelled'
          )
    ), first_launch_history AS (
        SELECT distinct_id, min(timestamp) AS launched_at
        FROM local_history
        WHERE event = 'install:first_launch'
        GROUP BY distinct_id
    ), launch_weeks AS (
        SELECT *, toStartOfWeek(toTimeZone(launched_at, 'Asia/Seoul'), 1) AS week_start_kst
        FROM first_launch_history
    ), dated_launches AS (
        SELECT *, toDateTime64(toString(week_start_kst), 3, 'Asia/Seoul') AS week_at
        FROM launch_weeks
    ), launches AS (
        SELECT distinct_id, launched_at, week_start_kst
        FROM dated_launches
        WHERE week_at >= observation_start_utc
          AND week_at >= runtime_deployed_utc
          AND week_at >= edit_v1_deployed_utc
          AND week_at >= export_deployed_utc
          AND week_at >= cohort_start_utc
          AND week_at + INTERVAL 7 DAY <= cohort_end_utc
          AND week_at + INTERVAL 14 DAY <= observation_end_utc
    ), edits AS (
        SELECT l.distinct_id, l.launched_at, l.week_start_kst,
               min(e.timestamp) AS edited_at
        FROM launches AS l
        INNER JOIN local_history AS e ON e.distinct_id = l.distinct_id
        WHERE e.event = 'craft:first_edit'
          AND JSONExtractRaw(e.properties, 'definition_version') = '1'
          AND e.timestamp > l.launched_at
          AND e.timestamp < l.launched_at + INTERVAL 7 DAY
        GROUP BY l.distinct_id, l.launched_at, l.week_start_kst
    ), starts AS (
        SELECT distinct_id, properties.attempt_id AS attempt_id,
               properties.surface AS surface, min(timestamp) AS started_at
        FROM local_history
        WHERE event = 'export:attempt_started'
          AND properties.export_kind = 'video' AND properties.format = 'mp4'
          AND match(properties.attempt_id, '^[0-9a-f]{32}$')
          AND properties.surface IN ('studio', 'workflow', 'embed')
        GROUP BY distinct_id, properties.attempt_id, properties.surface
    ), terminals AS (
        SELECT distinct_id, properties.attempt_id AS attempt_id,
               properties.surface AS surface,
               minIf(timestamp, event = 'export:attempt_succeeded') AS succeeded_at,
               countIf(event = 'export:attempt_succeeded') AS success_deliveries,
               countIf(event IN ('export:attempt_failed', 'export:attempt_cancelled')) AS other_terminals
        FROM local_history
        WHERE event IN ('export:attempt_succeeded', 'export:attempt_failed', 'export:attempt_cancelled')
          AND properties.export_kind = 'video' AND properties.format = 'mp4'
          AND match(properties.attempt_id, '^[0-9a-f]{32}$')
          AND properties.surface IN ('studio', 'workflow', 'embed')
        GROUP BY distinct_id, properties.attempt_id, properties.surface
    ), after_edit_starts AS (
        SELECT d.distinct_id, d.week_start_kst, d.launched_at,
               s.attempt_id, s.surface, s.started_at
        FROM edits AS d
        INNER JOIN starts AS s ON s.distinct_id = d.distinct_id
        WHERE s.started_at > d.edited_at
          AND s.started_at < d.launched_at + INTERVAL 7 DAY
    ), video_users AS (
        SELECT DISTINCT s.distinct_id, s.week_start_kst
        FROM after_edit_starts AS s
        INNER JOIN terminals AS t ON t.distinct_id = s.distinct_id
            AND t.attempt_id = s.attempt_id AND t.surface = s.surface
        WHERE t.success_deliveries > 0 AND t.other_terminals = 0
          AND t.succeeded_at > s.started_at
          AND t.succeeded_at < s.launched_at + INTERVAL 7 DAY
    ), stage_users AS (
        SELECT distinct_id, week_start_kst, 'launch' AS stage FROM launches
        UNION ALL
        SELECT distinct_id, week_start_kst, 'edit_v1' AS stage FROM edits
        UNION ALL
        SELECT DISTINCT distinct_id, week_start_kst, 'video_start' AS stage FROM after_edit_starts
        UNION ALL
        SELECT distinct_id, week_start_kst, 'video_success' AS stage FROM video_users
    )
SELECT
    week_start_kst,
    countIf(stage = 'launch') AS first_launch_users,
    countIf(stage = 'edit_v1') AS first_edit_v1_users,
    countIf(stage = 'video_start') AS video_started_after_edit_users,
    countIf(stage = 'video_success') AS video_succeeded_after_edit_users,
    round(100.0 * countIf(stage = 'edit_v1')
        / nullIf(countIf(stage = 'launch'), 0), 2) AS launch_to_edit_pct,
    round(100.0 * countIf(stage = 'video_success')
        / nullIf(countIf(stage = 'launch'), 0), 2) AS launch_to_video_pct,
    round(100.0 * countIf(stage = 'video_success')
        / nullIf(countIf(stage = 'edit_v1'), 0), 2) AS edit_to_video_pct,
    round(100.0 * countIf(stage = 'video_success')
        / nullIf(countIf(stage = 'video_start'), 0), 2) AS started_user_to_video_pct
FROM stage_users
GROUP BY week_start_kst
ORDER BY week_start_kst
```

Hosted has no npm `install:first_launch` contract: B has **no hosted denominator
or hosted launch-conversion estimate**. A provides hosted visit users; D reports
`playground:opened`, `playground:first_edit` and hosted `craft:first_edit`
separately with definition coverage. Those marginal counts are not an ordered
hosted conversion rate. Playground and Studio first edits must never be pooled
into B. An attempt started before the first edit remains outside B even when
its success is after the edit; an unedited sample export does not activate it.
Unresolved/failed attempts remain in the started-user denominator; repeated
attempts by one ID do not inflate any user stage.

## C. Next-week return to an observed edit v1

For each complete week W and surface/population, the denominator is distinct
IDs with at least one numeric-v1 first-edit event in W, whether new or existing.
The numerator is those same IDs with such an event in the immediately following
KST week W+1. W+2 alone is not a next-week return. The whole interval
`[W, W + 14 days)` must be observable after the relevant rollouts. Right-edge
immature cohorts are **omitted from both numerator and denominator**, not
reported as nonreturners. A user can enter several weekly cohorts; do not sum
weekly denominators and call the sum unique people.

Local Studio, hosted Studio and hosted Playground are separate rows. Matching
requires the same population/surface and exact ID; there is no hosted-to-local
or Playground-to-Studio identity bridge. Week ordering makes the return
strictly later than the cohort edit. The metric remains mount-limited as
explained above, even when the same person keeps editing a sample.

```sql
WITH
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS observation_start_utc,
    toDateTime64('2026-09-13 15:00:00', 3, 'UTC') AS observation_end_utc,
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS runtime_deployed_utc,
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS edit_v1_deployed_utc,
    toDateTime64('2026-08-02 15:00:00', 3, 'UTC') AS cohort_start_utc,
    toDateTime64('2026-09-13 15:00:00', 3, 'UTC') AS cohort_end_utc,
    edit_events AS (
        SELECT distinct_id,
            if(properties.distribution = 'npm', 'local_studio',
                if(event = 'craft:first_edit', 'hosted_studio', 'hosted_playground')) AS population,
            toStartOfWeek(toTimeZone(timestamp, 'Asia/Seoul'), 1) AS week_start_kst
        FROM events
        WHERE timestamp >= observation_start_utc
          AND timestamp < observation_end_utc
          AND JSONExtractRaw(properties, 'internal_qa') != 'true'
          AND JSONExtractRaw(properties, 'definition_version') = '1'
          AND (
              (event = 'craft:first_edit' AND properties.distribution = 'npm'
               AND properties.origin_kind = 'local')
              OR (event IN ('craft:first_edit', 'playground:first_edit')
                  AND properties.distribution = 'hosted' AND properties.origin_kind = 'hosted')
          )
    ), edit_weeks AS (
        SELECT DISTINCT population, distinct_id, week_start_kst,
            toDateTime64(toString(week_start_kst), 3, 'Asia/Seoul') AS week_at
        FROM edit_events
    ), cohort AS (
        SELECT * FROM edit_weeks
        WHERE week_at >= observation_start_utc
          AND week_at >= runtime_deployed_utc
          AND week_at >= edit_v1_deployed_utc
          AND week_at >= cohort_start_utc
          AND week_at + INTERVAL 7 DAY <= cohort_end_utc
          AND week_at + INTERVAL 14 DAY <= observation_end_utc
    ), returners AS (
        SELECT DISTINCT c.population, c.distinct_id, c.week_start_kst
        FROM cohort AS c
        INNER JOIN edit_weeks AS n ON n.distinct_id = c.distinct_id
            AND n.population = c.population
        WHERE n.week_at = c.week_at + INTERVAL 7 DAY
    ), stages AS (
        SELECT population, distinct_id, week_start_kst, 'cohort' AS stage FROM cohort
        UNION ALL
        SELECT population, distinct_id, week_start_kst, 'return' AS stage FROM returners
    )
SELECT
    population, week_start_kst,
    countIf(stage = 'cohort') AS eligible_edit_v1_users,
    countIf(stage = 'return') AS next_week_edit_v1_users,
    round(100.0 * countIf(stage = 'return')
        / nullIf(countIf(stage = 'cohort'), 0), 2) AS next_week_return_to_edit_pct
FROM stages
GROUP BY population, week_start_kst
ORDER BY week_start_kst, population
```

## D. Coverage, explicit exclusions and definition/deployment versions

Run D over the **same observation bounds**, including partial/deployment weeks
and immature weeks: it diagnoses coverage, not conversion. Unlike A-C it keeps
internal-marked rows to show their excluded sample size;
`qa_marker_json = 'true'` identifies the excluded rows. Empty raw JSON means
that the key is missing; `null` is explicit JSON null; quoted `"1"` is a string
version and unquoted `1` is numeric v1. Raw values are
kept separate so an alias or cast cannot merge missing/invalid/versioned data.
`event_deliveries` includes repeated deliveries, whereas `distinct_ids` is exact
within the displayed cell. **Do not sum cell-level distinct counts** to obtain
a cross-version/week/event user count; A-C perform their own deduplication.

```sql
WITH
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS observation_start_utc,
    toDateTime64('2026-09-13 15:00:00', 3, 'UTC') AS observation_end_utc,
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS runtime_deployed_utc,
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS edit_v1_deployed_utc,
    toDateTime64('2026-08-01 00:00:00', 3, 'UTC') AS export_deployed_utc,
    coverage_events AS (
        SELECT distinct_id, event,
            toStartOfWeek(toTimeZone(timestamp, 'Asia/Seoul'), 1) AS week_start_kst,
            if(timestamp < runtime_deployed_utc, 'pre_runtime', 'post_runtime') AS runtime_era,
            if(timestamp < edit_v1_deployed_utc, 'pre_edit_v1', 'post_edit_v1') AS edit_era,
            if(timestamp < export_deployed_utc, 'pre_export', 'post_export') AS export_era,
            JSONExtractRaw(properties, 'distribution') AS distribution_json,
            JSONExtractRaw(properties, 'origin_kind') AS origin_kind_json,
            JSONExtractRaw(properties, 'install_kind') AS install_kind_json,
            JSONExtractRaw(properties, 'app_version') AS app_version_json,
            JSONExtractRaw(properties, 'internal_qa') AS qa_marker_json,
            JSONExtractRaw(properties, 'definition_version') AS definition_version_json,
            JSONExtractRaw(properties, 'export_kind') AS export_kind_json,
            JSONExtractRaw(properties, 'format') AS format_json,
            JSONExtractRaw(properties, 'surface') AS surface_json,
            if(match(properties.attempt_id, '^[0-9a-f]{32}$'), 'valid', 'missing_or_invalid') AS attempt_id_coverage
        FROM events
        WHERE timestamp >= observation_start_utc
          AND timestamp < observation_end_utc
          AND event IN (
              '$pageview', 'app:session_started', 'app:session_ended', 'install:first_launch',
              'project:opened', 'scene:loaded', 'playground:opened',
              'craft:first_edit', 'playground:first_edit',
              'craft:first_action', 'playground:first_action',
              'export:attempt_started', 'export:attempt_succeeded',
              'export:attempt_failed', 'export:attempt_cancelled',
              'export:video_succeeded', 'export:blocking_frame_succeeded', 'export:keyframe_pack'
          )
    )
SELECT
    c.week_start_kst, c.event, c.runtime_era, c.edit_era, c.export_era,
    c.distribution_json, c.origin_kind_json, c.install_kind_json, c.app_version_json,
    c.qa_marker_json, c.definition_version_json, c.export_kind_json,
    c.format_json, c.surface_json, c.attempt_id_coverage,
    count() AS event_deliveries, uniqExact(c.distinct_id) AS distinct_ids
FROM coverage_events AS c
GROUP BY
    c.week_start_kst, c.event, c.runtime_era, c.edit_era, c.export_era,
    c.distribution_json, c.origin_kind_json, c.install_kind_json, c.app_version_json,
    c.qa_marker_json, c.definition_version_json, c.export_kind_json,
    c.format_json, c.surface_json, c.attempt_id_coverage
ORDER BY c.week_start_kst, c.event, c.app_version_json, c.qa_marker_json
```

Inspect these gaps before comparing weeks:

- Runtime dimensions on regular events vs `app:session_ended`; older beacons
  may lack `distribution`/`app_version`. Missing `install_kind` is expected for
  hosted, but a local schema gap. A does not use beacons to repair missing starts.
- Numeric v1 vs missing, quoted-string or other versions on **each** first-edit
  surface. Definition absence on a pageview/export is expected, not a failed
  first-edit contract. Never substitute legacy first-action events for edits.
- Lifecycle presence by `app_version`, kind, format, surface and valid attempt
  ID. Legacy-only success coverage is missing lifecycle coverage, not extra
  success. Missing terminals, mismatched IDs/metadata and terminal conflicts
  need separate delivery investigation using #272's diagnostic approach with
  the same external filter and fixed bounds; B's funnel alone is not a count
  of all orphan/conflicting attempts.
- Absent QA markers are **included**, but their historical internal-vs-external
  composition is unknowable. A missing marker is not proof of an external human.
  Hosted `$pageview`, `playground:opened`, hosted Studio edits and Playground
  edits have different scopes; native PostHog sessions and App mounts differ.
- First-launch marking occurs when the CLI serves the first app HTML; delivery
  can still be blocked or the tab closed before capture. Older IDs, opt-out,
  DNT, SDK initialization races and lost events can make first-launch or edit
  coverage incomplete. The marker never enables disabled telemetry. Entirely
  unobserved users cannot be estimated from these queries.

## Rerunnable baseline procedure

1. Record the PostHog project/environment and execution UTC timestamp, query
   definition `issue270-cohorts-v1`, and the repository commit containing this
   document. Record exact observation/cohort bounds in UTC **and** their KST
   dates. The illustrative observation cutoff is `2026-09-13 15:00:00 UTC` =
   `2026-09-14 00:00:00 KST`; it is not a measured baseline.
2. Replace every block's constants with the same actual observation boundaries
   and the applicable deployment timestamps. Record npm/hosted release versions,
   deployment commit SHAs and rollout times for runtime #270, first edit #269
   (numeric definition 1), and export lifecycle #272 (event contract, no invented
   `definition_version` on export events). Query B begins after **all three**
   boundaries; A after runtime; C after runtime and first edit. Record the data
   retention/history floor because B scans first launches and attempt history
   before `observation_start_utc`. Do not bound that history scan to the cohort
   for speed: doing so relabels old users/attempts as new.
3. Run D read-only and retain its result with A-C. Report included false/missing
   marker deliveries and distinct-ID cells separately from excluded boolean-true
   cells, runtime dimension gaps, observed `app_version` values, first-edit
   version coverage, and lifecycle/legacy-only coverage. Distinguish "not
   applicable", "no eligible denominator", "not instrumented/not observed" and
   an observed zero. If a metric lacks coverage, publish that gap rather than a
   synthetic rate. Release timestamps alone do not demonstrate client coverage.
4. Run A, B and C unchanged except for the documented constants. Preserve SQL
   text and result CSVs in the analysis record (not new production dashboards).
   For **every reported rate**, publish its integer numerator and denominator,
   KST cohort Monday/Sunday, observation cutoff, definition and deployment
   versions. A: active IDs and 2+-day IDs; B: launch, edit, after-edit-start and
   after-edit-success IDs; C: eligible edit IDs and next-week edit IDs. Report
   hosted coverage separately; no hosted install denominator exists. List weeks
   omitted for deployment/partial observation or immature conversion/retention.
5. State whether queries were actually executed, the sample sizes returned, and
   any query/result limit or truncation. This change supplies definitions only:
   **production baseline dates, deployment versions and sample sizes are not
   measured here**. Use `not run`/`unavailable`, never fabricated zeros. No
   production credentials or dashboard mutation is necessary to review the SQL.
6. Re-run the saved SQL at the same event-time cutoff to reproduce the analysis;
   record ingestion lag/backfills, retention deletion and changed source data
   that can alter results despite fixed event-time boundaries. Freeze exported
   results for exact historical comparisons; the event store is not an immutable
   snapshot. Compare equivalent complete, mature weeks only, and carry small
   sample sizes and coverage caveats into any product decision.

## Representative fixture expectations (not production results)

These scenarios specify query behavior for the executable fixture owned by the
analytics change; this document does not claim that prose is an executed test.

| Scenario | Expected result |
| --- | --- |
| Boolean `internal_qa: true` on otherwise qualifying local or hosted events | Excluded from every A-C step; visible as excluded coverage in D. |
| Boolean false or missing marker on `http://localhost:5250` / `127.0.0.1` events with npm/local dimensions | Included; hostname, country, clone label and port cannot turn them into internal traffic. |
| One stable ID on two ports, with repeated deliveries and several sessions on one KST day | One A user and one active day; each B stage counts the ID at most once. A second observed active day makes exactly one 2+-day user. |
| Two unrelated IDs with identical browser/device/IP characteristics | Two users, no identity merge. A hosted ID is not joined to a local ID. |
| `2026-08-02 14:59:59 UTC` then `2026-08-02 15:00:00 UTC` | Sunday Aug 2 KST then Monday Aug 3 KST: different weeks/days. The latter starts the example cohort. An event exactly at the observation cutoff is excluded. |
| A rollout midweek, or an observation cutoff midweek | The partial week is coverage-only, not an A-C cohort. |
| With the example cutoff, an edit in the KST week beginning Sep 7 | Its Sep 14-20 return week is unobserved, so no C denominator. The Aug 31 cohort is mature; an edit during Sep 7-13 is its next-week return. Sep 7 launch weeks are also immature in B. |
| An old launch before the cohort plus a duplicate launch inside it | Not a new B user; the history minimum remains before the cohort. |
| CLI telemetry off, then on, after a recorded first launch | New anonymous ID can count in A/C, but the retained receipt prevents another `install:first_launch`; it is absent from B's launch denominator. |
| A numeric-v1 edit before launch, followed by a numeric-v1 edit after launch | B selects the first **eligible after-launch** edit. A prelaunch-only edit cannot convert. String `"1"`, missing version, v2 and legacy first actions never count as v1. |
| Success without a start, equal/reversed timestamps, wrong ID/surface/kind/format, or legacy-only video success | No B video conversion. A start before edit stays outside the funnel even if success follows edit. |
| One paired video attempt after edit succeeds, alongside duplicate deliveries/another successful attempt | One video-success user, not multiple successes. A failed/cancelled terminal on the same matched attempt makes that attempt ineligible; another clean ordered attempt may still convert the user. |
| A failed, cancelled or unresolved video attempt after edit, with no clean success | In B's started-user denominator, not its successful-user numerator. |
| Automatic starter or hosted sample load; project/scene switch; stored-handle restore with no authored edit | No B first-edit conversion or C return-to-edit; neither `project:opened` nor `scene:loaded` proves own-project reopen. A genuine launch/pageview may still count as A presence. |
| A cohort edit, followed only by a sample reload next week and an actual edit in W+2 | Not a next-week return. Only a numeric-v1 edit from the same exact ID and surface in W+1 qualifies. |
| Continued editing across midnight/week boundaries without a fresh App mount | May produce no new first-edit event: explicitly documented edit-retention coverage limit, not inferred nonuse. |

# Workflow, Agent and MCP execution outcomes

Issue #274 separates requested execution, control-plane completion and observed
application. The cut-over is the first deployed build containing this contract.
Historical `feature:used(mcp_connected)` is a connection signal, not work.

## Execution event contract

| Event | Exact properties |
| --- | --- |
| `workflow:run_requested` | `surface`, `run_id`, `node_count_bucket` |
| `workflow:run_succeeded` | `run_id`, `duration_bucket` |
| `workflow:run_failed`, `workflow:run_cancelled` | `run_id`, `duration_bucket`, `failure_code` |
| `workflow:result_applied` | `run_id` |
| `agent:turn_requested` | `surface`, `turn_id` |
| `agent:tool_executed` | `turn_id`, `tool_category`, `tool_name`, `outcome`, `duration_bucket` |
| `agent:turn_succeeded` | `turn_id`, `duration_bucket`, `authored`, `refused_bucket`, `tool_failed` (3.3.7), turn facts (3.3.7) |
| `agent:turn_failed` | `turn_id`, `duration_bucket`, `failure_code`, `provider`, `endpoint` (openai-compatible only), turn facts (3.3.7) |
| `agent:turn_cancelled` | `turn_id`, `duration_bucket`, `failure_code`, `provider` (3.3.7), turn facts (3.3.7) |
| `agent:result_applied` | `turn_id` |
| `mcp:tool_requested` | `request_id`, `tool_category`, `tool_name` |
| `mcp:tool_executed` | `request_id`, `tool_category`, `tool_name`, `outcome`, `duration_bucket` |
| `mcp:result_applied` | `request_id` |

- IDs are fresh 128-bit secure random values, encoded as 32 lowercase hex
  characters. They are held only for the execution, never persisted in scene,
  graph history or localStorage, and never derived from content or installation,
  session, model call, task or live command IDs. Missing randomness omits telemetry.
- Workflow `surface`: `workflow`. Agent `surface`: `studio` or `workflow`.
- `node_count_bucket`: `0`, `1-3`, `4-10`, `gte11`, for the evaluated graph.
- `duration_bucket`: `lt1s`, `1-3s`, `3-10s`, `10-30s`, `gte30s`, using the
  existing `bucketMs` boundaries. Runs/turns measure from request, tools from
  execution start. No raw duration reaches analytics.
- Workflow `failure_code`: `aborted`, `capture_failed`, `generation_failed`,
  `unknown` (including missing node input). Agent: `aborted`, `auth`,
  `rate_limited`, `tool_failed`, `upstream`, `network`, `timeout`,
  `truncated`, `key_refused`, `stale_scene`, `capability_missing`, `busy`,
  `invalid_request`, `unknown`.
  Never raw error
  prose.
- `agent:turn_failed` `provider`: the `agent:prompt_sent` provider of the same
  turn (absent when the turn had no staged prompt). `endpoint`: `local`, `lan`,
  `hosted` or `unknown`, for `openai-compatible` only (#1043). From 3.3.7 the
  provider the local agent ran the turn on replaces it when the sidecar reports
  one (any id off the `agent:prompt_sent` list is `other`), and every turn end
  the sidecar reports carries it, so supervisor and automatic turns have one too.
- Changed in 3.3.7, `tool_failed` on `agent:turn_succeeded`: a turn the model
  finished stays `agent:turn_succeeded` after failed tool calls, on both routes,
  and says how many failed: `0`, `1`, `2`, `3`, `4-5`, `6-10`, `gte11` (counted
  by the browser from the turn's `tool.done` frames, the same count as
  `agent:turn_summary.tool_failed`). Before 3.3.7 the Studio route sent such a
  turn as a plain `agent:turn_succeeded` (no trace of the failures) and the
  Workflow route sent it as `agent:turn_failed` with `failure_code`
  `tool_failed`; from 3.3.7 a Workflow turn's `tool_failed` code appears only
  when the turn itself failed. Split Workflow success rates by `app_version`.
- Turn facts (3.3.7, every `agent:turn_*` end the local agent reports, both
  routes; `bin/agent/turn-telemetry.mjs` `turnFacts`, values in
  `src/analytics-values.js` `AGENT_TURN_END_VALUES`):
  - `engine`: `lowvis` or `old` (`COZYCLAY_MOTION_ENGINE=old`).
  - `tokens_in`, `tokens_out`, `tokens_cache_read`: the turn's summed model
    usage, `0`, `lt1k`, `1k-10k`, `10k-100k`, `100k-1m`, `gte1m`.
  - `cost_cents`: the cost the model client computed for the turn, in US cents:
    `0`, `lt1`, `1-10`, `10-100`, `100-500`, `gte500`. `0` also when the
    provider reports no price.
  - `model_family`: `claude_opus`, `claude_sonnet`, `claude_haiku`,
    `claude_fable`, `claude_other`, `gpt`, `gemini`, `minimax`, `kimi`,
    `scripted` (a test's scripted model) or `other`; never the model id.
  - `tasks_dispatched`, `tasks_ok`, `tasks_failed`, `tasks_stopped`: on a task
    mode coordinator turn only, the tasks queued, done, incomplete or failed,
    and cancelled since the previous coordinator turn the page followed,
    `0`, `1`, `2`, `3`, `4-5`, `6-10`, `gte11`.
  A turn the browser ends itself (HTTP refusal, Stop, a stream with no
  terminal) has no facts. A terminal frame with a fact off its list is dropped
  whole, as before.
- New Agent codes, split out of `upstream` and `auth` in the analytics hygiene
  release (split by `app_version`; older rows keep the coarse code):
  - `key_refused`: the model provider rejected the key or credentials
    (provider `unauthorized`, including a message-only 401/403).
  - `auth` now means only the local sidecar: no sign-in (`AUTH_REQUIRED`) or a
    refused session, or a bare 401/403 without a code.
  - `stale_scene`: `STALE_SCENE`, `STALE_TARGET` or `STALE_ENVIRONMENT` (the
    scene changed underneath the turn).
  - `capability_missing`: `CAPABILITY_MISSING` (Studio runtime absent, live hub
    port in use) or `LIVE_HUB_UNAVAILABLE` (no connected editor).
  - `busy`: a turn is already running, or `TARGET_BUSY`, `SCOPE_BUSY`,
    `TARGET_NOT_READY`.
  - `invalid_request`: `INVALID_*`, HTTP 400, or another 4xx refusal such as
    409 `AMBIGUOUS_TARGET`.
  - `upstream`: provider trouble only, an HTTP 5xx or the runner's
    `overloaded` or `upstream` (or the provider's `server_error`). The runner
    says `upstream` only for a 5xx status or the provider's own 5xx words; a
    failure it cannot name is `unknown` (#1370). A 4xx status beside one of
    those codes reads by the status.
  - `timeout` (#1370): the provider took the request but its answer did not
    come in time. The runner's `timeout` (a message that says it timed out,
    such as the OpenAI SDK's `Request timed out.`, or a deadline exceeded), a
    headers/body timeout code (`UND_ERR_HEADERS_TIMEOUT`,
    `UND_ERR_BODY_TIMEOUT`) or a `TimeoutError`. A connect timeout
    (`ETIMEDOUT`, `UND_ERR_CONNECT_TIMEOUT`) never reached the server and
    stays `network`; a 504 status stays `upstream`.
  - `truncated` (#1370): the model's answer ended early, the runner's
    `truncated`: it used its whole output before any answer or tool call (an
    empty `length` stop), or its stream ended before the terminal event.
  - `network`: the request never got an HTTP answer. A fetch `TypeError`
    (offline, refused, DNS) or a socket code such as `ECONNRESET`, `ENOTFOUND`
    or `ETIMEDOUT` on the error or its `cause`. Read from `name`, `code` and
    `status` only, never the message. `network` covers both hops: browser to
    sidecar, and sidecar to provider. The sidecar sends the same code on its
    error frame for an error it throws itself, and a provider request that
    fails in the model client reads `network` from the thrown error's socket
    code or `TypeError`, kept before the client folds it into a string, or,
    when only that string survives, from the runner's existing message
    classification (`fetch failed`, `ECONNREFUSED`, ...). An HTTP status still
    wins over both.
  - `unknown`: anything else, including a code outside this set and an error
    whose fields throw.
  - Rows before the `network`/`unknown` split carry `upstream` for all three;
    rows before #1370 carry `upstream` for `timeout`, `truncated` and most of
    the runner's `unknown`; compare by `app_version`.
  Source tables: `src/workflow/agent-failure-codes.js` and
  `bin/agent/agent-failure-codes.mjs` (kept identical by
  `test/verify-agent-execution.mjs`).
- Agent `tool_category`: `workflow_read`, `workflow_write`, `workflow_run`,
  `frame_capture`, `image_generate`, `scene_write`, `scene_read`, `view`,
  `motion`, `planning`, `scripting`, `other`.
  The Studio families (`scene_read`, `view`, `motion`, `planning`,
  `scripting`) exist from 3.3.2; before it those calls are `other`, so
  compare by `app_version`. `motion` is the motion tool (`motion`,
  `motion_result`, `design_motion`). From the build after issue #1415,
  `run_action` takes the family of its action id and `quick_edit` the family
  of the tool it runs (before it both are `other`); `project.*`, `export.*`
  and `ai.*` actions fit no family and stay `other`. The main agent's task
  tools (`dispatch_task`, `dispatch_plan`, `steer_task`, `cancel_task`,
  `accept_task`, `reject_task`, `task_board`) are `planning`, `undo_task` is
  `scene_write`, and `describe_scene` and `describe_shot` are `scene_read`.
- MCP `tool_category`: `read`, `camera`, `scene_write`, `prompt_authoring`,
  `frame_capture`, `motion_generate`, `motion_apply`, `project_io`, `other`.
  `studio_commands` counts as `read`; `studio_run` stays `other` because its
  kind depends on its action, so read it by `tool_name`.
- MCP `tool_name` (on `mcp:tool_requested` and `mcp:tool_executed` only): the
  live tool that ran, one of `describe_scene`, `describe_shot`,
  `render_prompt`, `mark_camera_move`, `describe_camera_move`, `save_project`,
  `set_camera`, `frame_shot`, `add_character`, `place_character`,
  `remove_character`, `focus_character`, `place_object`, `import_mesh`,
  `sculpt_object`, `compare_sculpt`, `group_objects`, `update_object`,
  `remove_object`, `apply_batch`, `add_scene`, `switch_scene`, `open_project`,
  `capture_frame`, `studio_commands`, `studio_run`, `live_status`, or `other`
  for any name outside that list. Source: `MCP_TOOL_NAMES` in
  `src/analytics.js`, held equal to `liveWorkspaceTools` in
  `mcp/tool-handlers.mjs` plus `live_status` by `test/verify-analytics.mjs`.
  Rows sent before this change (and by older MCP servers) have no `tool_name`;
  before it, `studio_commands` counted as `other`. `live_status` has the
  category `read` and, from 3.3.7, its own name (before, `other`); it is not a
  live workspace tool, so the hub does not observe it today and no row carries it.
- `mcp:tool_requested` timing (changed in 3.3.7): the hub sends it when the
  call starts, to the editor socket the call started on, and the tab captures it
  at once; `mcp:tool_executed` follows when the call ends, only on that socket
  and only after its request. A call that never ends, or whose tab went away,
  leaves its request without a terminal, so requested minus executed is the
  loss. Before 3.3.7 the hub sent both at the end and the tab released them as
  a pair, so requested always equalled executed.
- Agent `tool_name` (on `agent:tool_executed`, #1414): the agent's own tool
  that ran, one of the names in `AGENT_TOOL_NAMES` (`src/analytics-values.js`): the
  Studio tools (`inspect_studio`, `run_action`, ...), the motion tool
  (`motion`, `motion_result`), `plan`, `script`, the task coordinator's tools
  (`design_motion`, `dispatch_task`, ...), the Workflow canvas tools and
  `capture_blocking_frame`, or `other` for any name outside that list. The list
  is held equal to the tool registry by `test/verify-agent-tool-telemetry.mjs`.
  Rows sent before this change have no `tool_name`; split by `app_version`.
- Agent tool `outcome`: `succeeded`, `failed`, `cancelled`. MCP also permits
  `uncertain` when editor acknowledgement/verification cannot establish an
  outcome. Uncertainty is not an ordinary failure or confirmed application.

The Run button, node run callbacks and Agent canvas run share the Workflow
runner. Scene-only capture uses its own single-node run. Captured frames and
generated images/videos written to canvas nodes emit at most one
`workflow:result_applied` per run. Empty or text-only evaluation does not claim
image/video application. Passive Motion Input document synchronization is not
proof that a Studio decoder applied motion. A partial output can be applied
before a later node fails. Overlapping runs do not cancel earlier work; only an
actual abort is classified as cancellation. No new cancel UI is added.

Agent requests are owned by the browser turn boundary so HTTP refusal and an
explicit Stop are observable. A stream ending without a confirmed terminal is
not success. Model retries within the same turn keep that turn; a user retry
starts a new ID. Applied output needs an acknowledged editor change, not a
successful read, focus or text response. Several applied tools contribute at
most one application per turn.
The current Agent application receipt covers inserted canvas/reference nodes and
new connections. Summarized update/removal responses and potentially stale
`run_workflow` outputs do not establish a new application; those paths remain
unobserved by the Agent application counter. Workflow's own output receipt is
separate and must not be copied into the Agent count.

MCP reports only into the selected connected editor through sanitized live
frames; the browser revalidates, deduplicates and calls the existing analytics
and opt-out gate. There is no server analytics client. Memory-only sessions,
ambiguous/stale workspace routing and disconnected stages are unobserved, not
zero use. Reconnecting never replays execution telemetry.
Same-value mutations and rolled-back batches do not count as applied. A
partially applied failed batch can have a failed execution and an application.
State comparisons stay inside the local hub; if a handler has no prior
description, one best-effort baseline read supplies no-op evidence. A missing
baseline omits application instead of blocking the real mutation.

Semantic edit, export and motion lifecycle hooks remain the owners of those
signals. Execution adapters never emit parallel first-edit, export or generation
events. One Agent turn can call a Workflow run: those are nested execution units,
not two independent user intentions. Do not sum channels or add their applied
observations to first-edit/export/motion counts.

## Seven-day requested, completed and applied execution by channel

This HogQL query creates one row per channel and correlation ID, deduplicates
stage deliveries and requires ordered stages. Applications are independent of
completion: a failed run may have partial output. A channel without an observed
request has no demand denominator.

```sql
WITH stages AS (
    SELECT
        multiIf(startsWith(event, 'workflow:'), 'workflow',
            startsWith(event, 'agent:'), 'agent', 'mcp') AS channel,
        multiIf(startsWith(event, 'workflow:'), toString(properties.run_id),
            startsWith(event, 'agent:'), toString(properties.turn_id),
            toString(properties.request_id)) AS execution_id,
        timestamp,
        event IN ('workflow:run_requested', 'agent:turn_requested',
            'mcp:tool_requested') AS requested,
        event IN ('workflow:run_succeeded', 'agent:turn_succeeded')
            OR (event = 'mcp:tool_executed' AND properties.outcome = 'succeeded') AS succeeded,
        event IN ('workflow:run_failed', 'agent:turn_failed')
            OR (event = 'mcp:tool_executed' AND properties.outcome = 'failed') AS failed,
        event IN ('workflow:run_cancelled', 'agent:turn_cancelled')
            OR (event = 'mcp:tool_executed' AND properties.outcome = 'cancelled') AS cancelled,
        event = 'mcp:tool_executed' AND properties.outcome = 'uncertain' AS uncertain,
        event IN ('workflow:result_applied', 'agent:result_applied',
            'mcp:result_applied') AS applied
    FROM events
    WHERE timestamp >= now() - INTERVAL 7 DAY AND timestamp < now()
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND event IN (
          'workflow:run_requested', 'workflow:run_succeeded',
          'workflow:run_failed', 'workflow:run_cancelled', 'workflow:result_applied',
          'agent:turn_requested', 'agent:turn_succeeded',
          'agent:turn_failed', 'agent:turn_cancelled', 'agent:result_applied',
          'mcp:tool_requested', 'mcp:tool_executed', 'mcp:result_applied'
      )
), per_execution AS (
    SELECT channel, execution_id,
        countIf(requested) AS requests,
        minIf(timestamp, requested) AS requested_at,
        max(succeeded) AS succeeded, max(failed) AS failed,
        max(cancelled) AS cancelled, max(uncertain) AS uncertain,
        minIf(timestamp, succeeded OR failed OR cancelled OR uncertain) AS terminal_at,
        max(applied) AS applied, minIf(timestamp, applied) AS applied_at
    FROM stages
    WHERE match(execution_id, '^[a-f0-9]{32}$')
    GROUP BY channel, execution_id
), outcomes AS (
    SELECT *, succeeded + failed + cancelled + uncertain AS terminal_kinds
    FROM per_execution
)
SELECT channel,
    countIf(requests > 0) AS attempted_executions,
    countIf(requests > 0 AND terminal_kinds = 1 AND terminal_at >= requested_at) AS completed_executions,
    countIf(requests > 0 AND terminal_kinds = 0) AS unresolved_executions,
    countIf(requests > 0 AND terminal_kinds = 1 AND succeeded = 1 AND terminal_at >= requested_at) AS succeeded_executions,
    countIf(requests > 0 AND terminal_kinds = 1 AND failed = 1 AND terminal_at >= requested_at) AS failed_executions,
    countIf(requests > 0 AND terminal_kinds = 1 AND cancelled = 1 AND terminal_at >= requested_at) AS cancelled_executions,
    countIf(requests > 0 AND terminal_kinds = 1 AND uncertain = 1 AND terminal_at >= requested_at) AS uncertain_executions,
    countIf(requests > 0 AND applied = 1 AND applied_at >= requested_at) AS executions_with_applied_output,
    countIf(requests > 0 AND succeeded = 1 AND terminal_kinds = 1 AND applied = 0) AS succeeded_without_observed_application,
    countIf(requests = 0) AS orphan_executions,
    countIf(terminal_kinds > 1) AS conflicting_outcomes,
    countIf(requests > 0 AND ((terminal_kinds > 0 AND terminal_at < requested_at)
        OR (applied = 1 AND applied_at < requested_at))) AS out_of_order
FROM outcomes
GROUP BY channel
ORDER BY channel
```

Use a fixed request interval ending before observation time for settled cohorts,
retaining subsequent stages through that observation time. Missing terminals or
applications include opt-out, interruption, tab closure and unsupported
observation paths, never an inferred failed mutation. Orphans can have starts
before the query window. Conflicting and out-of-order groups are telemetry-quality
diagnostics, not additional successes.

For Agent tool reliability, group `agent:tool_executed` by `tool_category` and
`outcome`, counting event UUIDs rather than distinct turn IDs: one turn may
execute several tools in the same category. Browser wire deduplication suppresses
repeat frames without collapsing separate tool invocations. Tool counts are not
Agent turn demand. For MCP category reliability, include requested `tool_category`
in `per_execution`; retain the request-ID cohort so missing terminal frames are
not silently excluded from the denominator. For per-tool reliability and the
applied ratio per tool, group the same cohort by requested `tool_name`; rows
without `tool_name` predate it.

This query applies #270's type-exact internal-QA exclusion to every source event.
Do not infer traffic or channel use from prompts, responses, arguments, labels,
paths or graph contents. Browser QA intercepts the SDK locally; these are
documented HogQL queries, not claimed live PostHog results.

## Agent tools by name (30 days)

Unexecuted sketch. Tool calls, not turns: count events, never mix them with
turn or person counts in one ratio. `run_action` is still one name for every
editor action.

```sql
SELECT
    properties.tool_name AS tool,
    properties.tool_category AS category,
    count() AS calls,
    countIf(properties.outcome = 'failed') AS failed,
    countIf(properties.outcome = 'cancelled') AS cancelled,
    round(100.0 * failed / nullIf(calls, 0), 1) AS failed_pct
FROM events
WHERE event = 'agent:tool_executed'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
  AND JSONHas(properties, 'tool_name')
GROUP BY tool, category
ORDER BY calls DESC
```

# Builder telemetry (issue #466)

Seven questions a CozyClay builder asks every week, and the event that answers
each one. Weeks are Monday to Sunday in Asia/Seoul; PostHog stores UTC, so bound
with `toDateTime('…', 'Asia/Seoul')`. Split `distribution` (npm vs hosted) in
every table, and exclude `internal_qa = true` with `JSONExtractRaw(properties, 'internal_qa') != 'true'`. Only versions that ship this
contract report it: before that release the new events are **unknown, not 0**.

| Question | Event |
| --- | --- |
| Do people use bone-level pose control? | `feature:used` `name = 'pose_edit'` (a real pose change) and `app:session_ended.pose_edit_bucket` |
| Where does it break? | `app:error` (type, source, bundle file + line/column) |
| Can their machine run it? | `device:profile` (GPU vendor/class, WebGL, CPU/memory, frame-rate bucket) |
| Where did the install come from? | `install:first_launch.heard_from` (`site`, `playground`, `installer` from `--via`) |
| What are they making, with whom? | `survey:use_case` (`use_case`, `team`) |
| Are they on the newest release? | `update_status` on every npm event (on `cli:launched` from 3.3.7) |

## Definition changes

- From 3.3.7 (launcher):
  - A source checkout sends nothing again. Releases 3.2.1 to 3.3.6 handed a
    clone's page a live config, so rows with `install_kind = 'clone'` exist
    only for those versions; leave them out of user counts.
  - `cli:launched.first_launch` is true until the analytics host has accepted
    one `cli:launched` saying so (the launcher's own receipt), or the page has
    confirmed `install:first_launch`. Before, it stayed true on every launch
    whose page could not confirm (a blocked browser). Count first launches with
    `uniq(distinct_id)`, not rows, across the change.
  - `cli:launched` carries `update_status` (`latest`, `outdated`, `unknown`),
    the same cached value the page starts with; earlier rows have none. It is
    read when the page is first served, so it is the answer of the last
    registry check before this run: `unknown` on an installation's first run
    and with update checks off. The page's rows correct an `unknown` once the
    run's own check lands; `cli:launched` is sent once and cannot.
  - Only a package whose signed marker matches its files sends (the gate
    3.2.1 to 3.3.6 skipped). An installed copy that was changed, repackaged or
    built without the signing key sends nothing and `cclay telemetry status`
    says `off (unofficial package: digest mismatch)`. If npm rows of a release
    stop altogether, check that line on a fresh `npx cozyclay@VERSION` first.
  - `cclay telemetry off` while an id exists writes both first-launch receipts,
    so the id minted by a later `on` never sends `install:first_launch` or
    `cli:launched` with `first_launch` true. The new id still counts as another
    person: the removed id is not kept in any form.

- `feature:used name = 'pose_edit'` meant **a pose saved to the library** before
  this release. From this release it means a real pose change through the
  semantic boundary, and library saves were `pose_save` (the library is gone; no
  new `pose_save` rows). Split by `app_version`;
  never add the two eras together.
- `action_count_bucket` no longer counts passive signals. Passive is exactly
  `app:session_started`, `app:session_ended`, `app:session_checkpoint`,
  `install:first_launch`, `app:error`, `device:profile`, `app:render_crash`,
  `app:gl_lost`, `app:gl_recovery` and every closed-schema event
  (`src/analytics-strict.js`: `edit:undone`, `edit:redone`, `update:*`,
  `guide:*`, `agent:turn_summary`, the `project:save_failed`,
  `project:autosave` and `project:imported` events, and the rest of that file).
  Everything else counts as one action each, also when the agent or an MCP
  client caused it: `agent:turn_requested`, every `agent:tool_executed`, the
  `agent:turn_*` end, `mcp:*`, `workflow:*`, `export:attempt_*`,
  `feature:used`, `scene:*` and `project:saved` / `project:opened`. One agent
  turn with ten tool calls moves the count by about 13. Builds before the
  analytics hygiene release also counted the removed `motion:backend_state`,
  so their `1-3` bucket includes sessions with no user action.
- Edit gestures: repeated edits of the same group less than one second apart
  (a bone drag, a gizmo move) count once.
- From 3.3.7, Workflow agent turns: a turn the model finished after failed tool
  calls is `agent:turn_succeeded` with `tool_failed` above `0`, as Studio turns
  always were; before, it was `agent:turn_failed` with `failure_code`
  `tool_failed`. Workflow agent success rates rise at 3.3.7; split by
  `app_version` ([execution contract](#execution-event-contract)). What is
  read from the same terminal follows it for those Workflow turns:
  `agent:turn_summary.outcome` and the next prompt's
  `agent:prompt_sent.prev_outcome` are `succeeded` (before, `failed`), and a
  model change after such a turn has `agent:model_changed.after_failure`
  `false` (before, `true`). Studio turns are unchanged in all three.
- From 3.3.7, `mcp:tool_requested` is sent when the call starts, not with its
  outcome, so requested can exceed executed; before, the two were always equal.

## Pose editing vs everything else (per session)

`app:session_ended` is a beacon without `$host`; split with `distribution`.

```sql
SELECT
    properties.distribution AS distribution,
    count() AS sessions,
    countIf(properties.pose_edit_bucket != '0') AS pose_sessions,
    countIf(properties.camera_edit_bucket != '0') AS camera_sessions,
    countIf(properties.object_edit_bucket != '0') AS object_sessions,
    countIf(properties.shot_edit_bucket != '0') AS shot_sessions,
    countIf(properties.pose_edit_bucket IN ('4-10', 'gte11')) AS heavy_pose_sessions
FROM events
WHERE event = 'app:session_ended'
  AND properties.pose_edit_bucket IS NOT NULL
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 7 DAY
GROUP BY distribution
```

## Top errors

`error_file`/`error_line`/`error_col` point into the release's minified bundle;
map them with a sourcemap build of the same `app_version`.

```sql
SELECT
    properties.app_version AS version,
    properties.error_type AS type,
    properties.error_source AS source,
    properties.error_file AS file,
    properties.error_line AS line,
    properties.error_col AS col,
    count() AS events,
    uniq(distinct_id) AS people
FROM events
WHERE event = 'app:error'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 7 DAY
GROUP BY version, type, source, file, line, col
ORDER BY people DESC, events DESC
LIMIT 20
```

## Machines

```sql
SELECT
    properties.distribution AS distribution,
    properties.gpu_vendor AS gpu,
    properties.gpu_class AS class,
    properties.frame_rate_bucket AS fps,
    uniq(distinct_id) AS people
FROM events
WHERE event = 'device:profile'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
GROUP BY distribution, gpu, class, fps
ORDER BY people DESC
```

## Install source, use case and update status

```sql
-- Install source: site, playground or installer can come from --via.
-- Blank means no accepted source was supplied and the prompt was skipped.
SELECT coalesce(properties.heard_from, '(blank)') AS source, uniq(distinct_id) AS installs
FROM events
WHERE event = 'install:first_launch' AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
GROUP BY source ORDER BY installs DESC;

-- Use case x team, answered after a successful export.
SELECT properties.use_case AS use_case, properties.team AS team, uniq(distinct_id) AS people
FROM events
WHERE event = 'survey:use_case' AND JSONExtractRaw(properties, 'internal_qa') != 'true'
GROUP BY use_case, team ORDER BY people DESC;

-- Share of npm users on the newest release in the last 7 days.
SELECT properties.update_status AS status, properties.app_version AS version, uniq(distinct_id) AS people
FROM events
WHERE event = 'app:session_started' AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 7 DAY
GROUP BY status, version ORDER BY people DESC;
```

## Launch host (30 days)

`launch_host` (#1414) is registered on every npm event and on `cli:launched`:
what started this launch, read on every launch, not only the first.
`desktop`: `COZYCLAY_DESKTOP=1` (the desktop app; it wins over the
`--via installer` the app also passes). `installer`: `--via installer` (the
macOS and Windows installers). `store`: `--via store` (the store package).
`none`: a terminal launch or a host that names none. Hosted pages omit it;
npm rows before this change have no `launch_host` (**unknown, not `none`**).
Unexecuted sketch.

```sql
SELECT
    coalesce(properties.launch_host, '(absent)') AS launch_host,
    count() AS sessions,
    uniq(distinct_id) AS people
FROM events
WHERE event = 'app:session_started'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
GROUP BY launch_host
ORDER BY sessions DESC
```

# White screens and GPU loss (app:render_crash, app:gl_lost, app:gl_recovery)

Three passive events (`src/crash-telemetry.js`). They never move
`action_count_bucket`. Builds before this release have no row: a missing
event is **unknown, not 0**. Exclude `internal_qa = true` with
`JSONExtractRaw(properties, 'internal_qa') != 'true'`.

## Event contract

| Event | Property | Values | Source | Cap |
| --- | --- | --- | --- | --- |
| `app:render_crash` | `error_type` | The `app:error` label set (`Error`, `TypeError`, ..., `DOMException`, `non_error`, `other`) | `ErrorBoundary.componentDidCatch` (`src/error-boundary.jsx`): the crash screen is showing | 2 per session |
| `app:render_crash`, `app:error` | `locale` | `en`, `ko`, `zh`, `other` | The studio UI language (`uiLocale`, `src/analytics-values.js`): the stored Settings choice, `en` when none. Not the browser language, so a crash under browser translation (English UI, `zh-*` browser) splits from one in the in-app Chinese UI (#1046). Builds before this release have no `locale`: unknown, not `en` | with the event |
| `app:gl_lost` | `kind` | `unavailable`, `context_lost` | `unavailable`: the one-time mount check behind the WebGL-unavailable overlay (`src/use-webgl-available.js`). `context_lost`: `ContextLossGuard` (`src/stage-canvas-rigs.jsx`) on `webglcontextlost` | 1 per kind per session |
| `app:gl_recovery` | `outcome`, `wait` | `outcome`: `restored` (the browser gave the context back), `reloaded` (from the notice), `left` (the page went away with the view still lost); `wait`: `lt1s`, `1-4s`, `4-15s`, `gte15s` | How a lost context ended (`src/gl-context-recovery.jsx`, sent by `src/crash-telemetry.js`) | 3 per outcome per session |

- No message, stack, component stack, file name or renderer string leaves.
- A caught render error does **not** also send `app:error`: React 19 hands a
  boundary-caught error to the boundary and the console only, never to window
  `error` (checked in a real browser, PR D). Every caught crash, including
  those past the cap, moves `app:friction_summary.errors` once.
- Both events wait for the analytics SDK to load, so a crash on the first
  render or WebGL missing at startup is still sent.
- A session can carry both `app:gl_lost` kinds; how a `context_lost` ended is
  `app:gl_recovery`.

## 1.4 Quit after a failure (update)

`app:render_crash` joins the failure set. The rest of the 1.4 sketch is
unchanged. Sketch, not executed against PostHog.

```sql
SELECT count() AS quits_after_failure
FROM events AS q
INNER JOIN (
  SELECT distinct_id, timestamp AS t FROM events
  WHERE event IN ('app:error', 'export:attempt_failed', 'agent:turn_failed', 'app:render_crash')
    AND JSONExtractRaw(properties, 'internal_qa') != 'true'
) AS f ON f.distinct_id = q.distinct_id
WHERE q.event = 'app:session_ended'
  AND JSONExtractRaw(q.properties, 'internal_qa') != 'true'
  AND f.t BETWEEN q.timestamp - INTERVAL 60 SECOND AND q.timestamp
```

## 5.9 White screens and GPU loss by GPU class (90 days)

Each failure joins the latest `device:profile` of the same person in the
window. Sketch, not executed against PostHog.

```sql
SELECT
    coalesce(d.gpu_class, 'no_profile') AS gpu_class,
    countIf(f.event = 'app:render_crash') AS render_crashes,
    countIf(f.event = 'app:gl_lost' AND f.kind = 'unavailable') AS gl_unavailable,
    countIf(f.event = 'app:gl_lost' AND f.kind = 'context_lost') AS gl_context_lost,
    uniq(f.distinct_id) AS people
FROM (
    SELECT distinct_id, event, properties.kind AS kind FROM events
    WHERE event IN ('app:render_crash', 'app:gl_lost')
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 90 DAY
) AS f
LEFT JOIN (
    SELECT distinct_id, argMax(properties.gpu_class, timestamp) AS gpu_class FROM events
    WHERE event = 'device:profile'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 90 DAY
    GROUP BY distinct_id
) AS d ON d.distinct_id = f.distinct_id
GROUP BY gpu_class
ORDER BY render_crashes + gl_unavailable + gl_context_lost DESC
```

Read counts beside each share: a handful of sessions can fill a row.

# Boot, playback, the guide, the agent panel and delete regret

Nine passive events (`src/studio-telemetry.js`, `src/playback-telemetry.js`,
`src/guide-telemetry.js`). They never move `action_count_bucket`. Builds
before this release have no row: a missing event is **unknown, not 0**.
Exclude `internal_qa = true` with
`JSONExtractRaw(properties, 'internal_qa') != 'true'`.

## Event contract

| Event | Property | Values | Source | Cap |
| --- | --- | --- | --- | --- |
| `studio:ready` | `boot` | `lt2s`, `2-5s`, `5-15s`, `gte15s` | `StudioReadyMark` (`src/main.jsx`): one rAF after the first React commit, `performance.now()` (navigation start origin). It waits for the SDK, never delays the render | 1 per session |
| `playback:summary` | `duration` | `lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m`, `gte5m` | The timeline's playback effect (`src/motion/timeline.jsx`): play until stop, unmount, or an fps/speed change | 10 per session |
| | `late_ticks` | `0`, `lt5`, `5-20`, `20-50`, `gte50` % | Timer ticks whose `createPlaybackClock` step count was over 1, out of all ticks. **An estimate of dropped frames, not measured render drops**: a late timer is a symptom of a busy main thread | |
| | `max_catchup` | `1`, `2`, `3-5`, `gte6` | The most frames one tick caught up | |
| | `fps`, `speed` | `12`, `24`, `30`, `60`, `other`; `0.5`, `1`, `2`, `other` | The take's frame rate and the playback speed | |
| | `measured_fps` | `device:profile.frame_rate_bucket` set: `lt20`, `20-40`, `40-55`, `gte55`, `unknown` | rAF frames counted during the same run | |
| `guide:opened` | `mode` | `animation`, `camera`, `demo`, `first_step` | `src/first-success-guide.jsx` (`animation`); `camera` is the camera tutorial (`src/camera-tutorial.jsx`, eight steps); `demo` the first-open tour (`src/studio-tour.jsx`); `first_step` the first-step card (`src/first-step-card.jsx`) | 1 per session |
| `guide:step` | `mode`, `step`, `step_ms` | `step` `1`-`4` (`1`-`8` in `camera`); `step_ms` the `duration` set | "I did this" / "Mark complete"; in `camera`, the studio reporting the step done; `step_ms` since opening or the previous step | 1 per step per session |
| `guide:dismissed` | `mode`, `reached` | `reached` `1`-`4` (`1`-`8` in `camera`): the step showing | Close or Skip before the last step. Closing the completed guide is not a dismissal | 1 per session |
| `guide:completed` | `mode` | | The last step marked done | 1 per session |
| `agent:panel_toggled` | `open`, `via` | bool; `key` (Cmd/Ctrl+B), `button` (toolbar or Workflow control) | The studio's agent-panel toggle (`src/App.jsx`) | 10 per session |
| `object:deleted_soon` | `age` | `lt2s`, `2-10s`, `10-60s`, `gte60s` | A delete (`src/domains/objects.js`) of an id the user added this session. Ids are slugs a re-created object reuses, so the age is an **estimate** | 10 per session |
| `object:delete_undone` | `age` | `lt2s`, `2-10s` | Undo (toast button or Cmd/Ctrl+Z) inside the 7 s delete-undo window; age from the delete | 10 per session |

- Every playback run, past the cap too, feeds
  `app:friction_summary.late_tick_ratio`. A hidden tab throttles timers to
  about 1 Hz, so a run left playing in the background reads as late.
- `cli:launched` (from 2026-11-29, #1407) is sent by the npm launcher itself, once per run, when the
  studio page is first served. Compare its unique ids with `app:session_started` to see how many npm
  runs the browser-side analytics miss (blockers, closed tabs). Properties: `distribution`,
  `app_version`, `origin_kind`, `os`, `install_kind`, `launch_host`, `internal_qa`, `first_launch`,
  and `update_status` from 3.3.7 (see Definition changes). From 4.0.0 it is also sent by
  `cclay scene serve` and `cozyclay mcp`, once their editor page is opened, and carries
  `launch_entry` (`studio`, `serve` or `mcp`). For a series across 3.x and 4.x count
  `launch_entry` `studio` or missing.
- `app:session_started` is sent by npm installs only. Hosted sessions start
  with `$pageview`; use it in place of `app:session_started` there.
- Hosted rows carry `app_version` from the deployed package version as of
  the change that added the fallback (the deploy sets no `VITE_APP_VERSION`).
  Earlier hosted rows have no `app_version`.

## 1.1 Step funnel (update: `studio:ready`)

Ordered funnel, 7-day window, by `distinct_id`, split by `app_version` and
`install_kind`: `app:session_started` -> `studio:ready` ->
`craft:first_action` -> `craft:first_edit` -> later steps. Sketch, not
executed against PostHog.

```sql
SELECT
    countIf(steps >= 1) AS started,
    countIf(steps >= 2) AS ready,
    countIf(steps >= 3) AS first_action,
    countIf(steps >= 4) AS first_edit
FROM (
    SELECT distinct_id, windowFunnel(7 * 86400)(toDateTime(timestamp),
        event = 'app:session_started', event = 'studio:ready',
        event = 'craft:first_action', event = 'craft:first_edit') AS steps
    FROM events
    WHERE event IN ('app:session_started', 'studio:ready', 'craft:first_action', 'craft:first_edit')
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 30 DAY
    GROUP BY distinct_id
)
```

## 1.5 Suspected white screens (30 days)

A session start with no `studio:ready` from the same person within 60 s.
Builds without `studio:ready` would all count, so filter to versions that
ship it. Sketch, not executed against PostHog.

```sql
SELECT count() AS starts, countIf(r.t IS NULL) AS no_ready_in_60s
FROM (
    SELECT distinct_id, timestamp AS t0 FROM events
    WHERE event = 'app:session_started'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 30 DAY
) AS s
LEFT JOIN (
    SELECT distinct_id, timestamp AS t FROM events
    WHERE event = 'studio:ready' AND timestamp >= now() - INTERVAL 30 DAY
) AS r ON r.distinct_id = s.distinct_id AND r.t BETWEEN s.t0 AND s.t0 + INTERVAL 60 SECOND
```

Several ready events can join one start; count distinct starts if the
numbers look high.

## 5.4 Deleted right after adding (90 days)

Sketch, not executed against PostHog.

```sql
SELECT
    event,
    properties.age AS age,
    count() AS events,
    uniq(distinct_id) AS people
FROM events
WHERE event IN ('object:deleted_soon', 'object:delete_undone')
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 90 DAY
GROUP BY event, age
ORDER BY event, indexOf(['lt2s', '2-10s', '10-60s', 'gte60s'], age)
```

`object:deleted_soon` is an estimate (slug ids), and both events cap at 10
per session: read them as "how many people", not as totals.

## 5.8 Playback lateness by GPU class (90 days)

Each summary joins the latest `device:profile` of the same person.
`late_ticks` is an **estimate** (late timer ticks), not measured render
drops; read it next to `measured_fps`. Sketch, not executed against PostHog.

```sql
SELECT
    coalesce(d.gpu_class, 'no_profile') AS gpu_class,
    p.late_ticks AS late_ticks,
    p.measured_fps AS measured_fps,
    count() AS runs,
    uniq(p.distinct_id) AS people
FROM (
    SELECT distinct_id, properties.late_ticks AS late_ticks, properties.measured_fps AS measured_fps FROM events
    WHERE event = 'playback:summary'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 90 DAY
) AS p
LEFT JOIN (
    SELECT distinct_id, argMax(properties.gpu_class, timestamp) AS gpu_class FROM events
    WHERE event = 'device:profile'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 90 DAY
    GROUP BY distinct_id
) AS d ON d.distinct_id = p.distinct_id
GROUP BY gpu_class, late_ticks, measured_fps
ORDER BY gpu_class, indexOf(['0', 'lt5', '5-20', '20-50', 'gte50'], late_ticks)
```

# Session friction summary

`app:friction_summary` is one passive event per session, sent by the same
end-of-session beacon as `app:session_ended` and validated by the same
sanitizer (`src/analytics-friction.js`, `src/analytics.js`). It never moves
`action_count_bucket`. Builds before this release have no row: the summary is
**unknown, not 0**. Exclude `internal_qa = true` with
`JSONExtractRaw(properties, 'internal_qa') != 'true'`.

## Event contract

| Property | Values | Source |
| --- | --- | --- |
| `active_time` | `lt1m`, `1-5m`, `5-15m`, `15-30m`, `gte30m` | The session duration bucket, identical to `app:session_ended.duration_bucket` |
| `refusals_ui`, `refusals_agent` | count bucket | Every refused command-bus run, by origin (`ui`, everything else). A cancel the caller asked for (`CANCELLED`) is not counted |
| `undos` | count bucket | Successful `edit.undo` runs from the UI. Agent undos and no-op undos are not counted |
| `errors` | count bucket | Every reported window error and unhandled rejection, including repeats that `app:error`'s 10-signature dedupe does not send, plus every render error the crash screen caught (`app:render_crash`) |
| `long_tasks`, `long_task_max` | count bucket; `lt50`, `50-150`, `150-500`, `500-2000`, `gte2000` ms | `PerformanceObserver` `longtask` entries. Where the browser does not report long tasks (feature-detected), the values stay `0` / `lt50`: **unsupported, not smooth** |
| `compiles` | count bucket | Every `motion.compile` draft, including those past `motion:draft_compiled`'s 50-per-session cap |
| `late_tick_ratio` | `0`, `lt5`, `5-20`, `20-50`, `gte50` % | Every playback run's late timer ticks out of all its ticks (`playback:summary`, past its cap too). An **estimate** of dropped frames, not measured render drops; `0` with no playback |
| `rage_clicks`, `dead_clicks` | count bucket | Every rage and dead click (`ui:rage_click`, `ui:dead_click`), including those past their per-control caps and cooldown |
| `shortcut_ignored`, `search_empty` | count bucket | Every ignored shortcut (`shortcut:ignored`) and empty search (`search:no_results`), including those past their caps |
| `nav_thrash`, `camera_thrash` | count bucket | Every `nav:thrash` and `camera:thrash` window, including those inside a cooldown |

Count bucket: `0`, `1`, `2`, `3`, `4-5`, `6-10`, `gte11`. A detector with
its own event emits it only up to that event's per-session cap and then only
counts here, so `app:friction_summary` is the uncapped total.

Unload delivery is best effort: a crashed or killed tab sends neither end
event. Compare summaries with `app:session_ended` from the same build, not
with every `app:session_started`. From the build after issue #1421 such a
session leaves its last `app:session_checkpoint` when its tab was hidden at
least once (see Session checkpoints below).

## 5.10 Session friction by active time (7 days)

```sql
SELECT
    properties.active_time AS active_time,
    count() AS sessions,
    countIf(properties.refusals_ui != '0') AS with_ui_refusal,
    countIf(properties.refusals_agent != '0') AS with_agent_refusal,
    countIf(properties.undos != '0') AS with_undo,
    countIf(properties.errors != '0') AS with_error,
    countIf(properties.long_tasks != '0') AS with_long_task,
    countIf(properties.long_task_max IN ('500-2000', 'gte2000')) AS with_task_over_500ms
FROM events
WHERE event = 'app:friction_summary'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 7 DAY
GROUP BY active_time
ORDER BY indexOf(['lt1m', '1-5m', '5-15m', '15-30m', 'gte30m'], active_time)
```

Read counts beside each share: at about 120 sessions in 90 days a row can
hold a handful of sessions. A bucket is a range, so sum sessions, never the
bucket labels.

# Session checkpoints

`app:session_checkpoint` (issue #1421) carries the summary the two end events
carry, sent when the Studio tab is hidden (`visibilitychange` to `hidden`) by the
same beacon path and validators (`src/analytics-session.js`). A session that
ends in a crash, a killed process, a sleeping laptop or a discarded tab sends
no end event. When its tab was hidden at least once, its last checkpoint
stands in for the end row. Measured over the 30 days before this change: the
npm Studio sent `app:session_started` 7033 times and `app:session_ended` 5493
times, so 22% of starts have no end row.

A checkpoint is the session at its last counted hide, not at its real end: a
lower bound. Work done after that hide in a tab that stayed visible is not in
it, and a session whose tab was never hidden before it died sends none. How
many of the lost sessions the checkpoints recover is not measured yet.

`app:session_ended` and `app:friction_summary` are unchanged: once per page
load, on unload. Builds before issue #1421 send no checkpoint: **unknown, not
0**. The checkpoint is passive and never moves `action_count_bucket`.

## Event contract

| Property | Values | Source |
| --- | --- | --- |
| `session_id` | random UUID | The page-load id, made once when the page loads. The same value is on `app:session_started`, every checkpoint and `app:session_ended` of that page load |
| `checkpoint_seq` | `1` to `20` | The checkpoint's number in the page load, rising by one |
| `duration_bucket`, `action_count_bucket`, `scenes_touched`, `*_edit_bucket` | as on `app:session_ended` | The session so far |
| friction counters | as on `app:friction_summary` | Every counter except `active_time`, which equals `duration_bucket` |

Volume bounds (`src/analytics-session.js`):

- None in the first 15 s of a page load: a tab opened in the background or
  closed at once has an all-zero summary and is counted by its page view
  (and, on npm, by its start row).
- At least 60 s between two checkpoints: the shortest duration bucket is a
  minute wide, so faster tab switching would only repeat one summary.
- None when the summary (duration bucket included) equals the last one sent.
- At most 20 per page load, and none after the page has ended.

A skipped hide is not retried and uses no number: the next checkpoint leaves
at the next hide that passes the bounds. A hide skipped by the gap is at most
60 s newer than the last checkpoint; after the 20th nothing more is sent.

`app:session_started` (npm only) gains `session_id` in the same build; older
start rows have none, so join starts to checkpoints and ends only on newer
builds. The hosted Studio sends checkpoints and end rows but no start row.

## 5.11 Session length per session id: end row, else last checkpoint (7 days)

```sql
SELECT
    source,
    duration_bucket,
    count() AS sessions
FROM (
    SELECT
        properties.session_id AS session_id,
        countIf(event = 'app:session_ended') > 0 AS ended,
        if(ended, 'ended', 'checkpoint') AS source,
        if(ended,
            argMaxIf(properties.duration_bucket, timestamp, event = 'app:session_ended'),
            argMaxIf(properties.duration_bucket, toInt(properties.checkpoint_seq), event = 'app:session_checkpoint')) AS duration_bucket
    FROM events
    WHERE event IN ('app:session_ended', 'app:session_checkpoint')
      AND properties.session_id IS NOT NULL
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 7 DAY
    GROUP BY session_id
)
GROUP BY source, duration_bucket
ORDER BY source, indexOf(['lt1m', '1-5m', '5-15m', '15-30m', 'gte30m'], duration_bucket)
```

The inner query is one row per page load; select its `session_id` and
`duration_bucket` for a per-session list. `source` = `checkpoint` counts the
sessions that only checkpoints report; their `duration_bucket` is a lower
bound (the last counted hide). Run on 2026-11-29 before the release it
returns only `ended` rows. End rows from builds before issue #1415 carry the
SDK session id, which can name several page loads on the hosted site; such an
id counts once here. The same pattern takes any friction counter from
`app:friction_summary` (no `session_id` there: pair it with the end row by
`distinct_id` and time) or from the last checkpoint.

# Shortcut, search and thrash friction

Six passive events that never move `action_count_bucket`
(`src/shortcut-friction.js`, `src/search-friction.js`, `src/thrash-friction.js`).
Every property is a closed value checked by `src/analytics-strict.js`. None
carries a key character, search text, tab or mode name, or camera position.
Keys typed into an `input`, `textarea`, `select` or contenteditable element,
and keys of an IME composition, are never looked at. "No edit in between" is
the bus's user-edit path (`src/command-bus-telemetry.js` `lastUserEditAt`):
agent, MCP, undo and redo receipts never count as an edit. Builds before this
release have no rows (**unknown, not 0**).

## Event contract

| Event | Property | Values | Source |
| --- | --- | --- | --- |
| `shortcut:ignored` | `key_class` | `undo`, `redo`, `mode`, `transform`, `frame`, `duplicate`, `delete` | The global key handler (`src/App.jsx` `onKeyDown`; undo and redo read the bus receipt) |
| | `reason` | `no_selection`, `wrong_mode`, `workflow_mode`, `busy`, `empty_history` | See below |
| `shortcut:unbound` | `combo` | `copy`, `paste`, `cut`, `select_all`, `group`, `find`, `rename`, `help` | A window bubble-phase `keydown`, judged after dispatch: no Studio handler called `preventDefault` |
| `help:shortcuts_opened` | none | | Help > Keyboard shortcuts (`src/shell/MenuBar.jsx`) |
| `search:no_results` | `surface` | `assets`, `outliner` | The Content browser's empty search (folders and Log), the Outliner's "No matches" |
| | `query_len` | `1`, `2-3`, `4-8`, `gte9` | Trimmed length of a query unchanged for 1 s |
| `nav:thrash` | `surface` | `dock_tab`, `mode`, `agent_panel` | Dock tab flips (`StudioShell.jsx`), mode switches (`selectWorkflowMode`), agent panel toggles (Cmd/Ctrl+B and the toolbar control, `App.jsx`) |
| | `switches` | `4-5`, `6-10`, `gte11` | Switches in the 10 s window that opened at 4 |
| | `window_s` | `10` | |
| `camera:thrash` | `gestures` | `6-10`, `gte11` | Orbit, fly and pan drags that moved the view (`src/controls.jsx` gesture end) in the 20 s window that opened at 6 |
| | `kind_mix` | `orbit`, `fly`, `pan`, `mixed` | One kind, or `mixed` |
| | `window_s` | `20` | |

`shortcut:ignored` reasons, each from a real refusal in the handler:

| `key_class` | `reason` | When |
| --- | --- | --- |
| `undo`, `redo` | `empty_history` | Ctrl/Cmd+Z or Ctrl/Cmd+Shift+Z with nothing to step (bus `noop`) |
| `undo`, `redo` | `busy` | The bus refused the step (the last edit belongs to a running task) |
| `mode` | `workflow_mode` | 2 with no rig to pose |
| `transform` | `wrong_mode` | E in Pose mode (W and R are its IK tools; E has none) |
| `frame`, `duplicate`, `delete` | `no_selection` | F, Ctrl/Cmd+D, Delete/Backspace with nothing selected that the key acts on, and no other handler claimed it |

Caps: `shortcut:ignored` 5 per `key_class`, `shortcut:unbound` 3 per
`combo`, `help:shortcuts_opened` 3, `search:no_results` 3 per `surface` per
session. `nav:thrash` and `camera:thrash` have a 30 s cooldown (per surface for
`nav:thrash`). The `app:friction_summary` counters `shortcut_ignored`,
`search_empty`, `nav_thrash` and `camera_thrash` count every occurrence,
including those past a cap or inside a cooldown.

Blind spots. A capture-phase handler that stops a key (`src/controls.jsx`
Escape during navigation, `src/object-gizmo.jsx` Escape during a drag) never
reaches the unbound listener; neither handles a listed combo. A browser that
keeps a combo for itself (for example a tab-search shortcut) never delivers it
to the page. Escape and Space (play) have no path that refuses, so they are
not key classes.

## 5.5 Shortcuts that did nothing, and combos people expect (90 days)

Unexecuted sketch.

```sql
SELECT
    event,
    coalesce(properties.key_class, properties.combo) AS key_or_combo,
    properties.reason AS reason,
    count() AS presses,
    count(DISTINCT distinct_id) AS people
FROM events
WHERE event IN ('shortcut:ignored', 'shortcut:unbound')
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 90 DAY
GROUP BY event, key_or_combo, reason
ORDER BY people DESC
```

Rank by `people`, not `presses`: the caps hold one person to 5 or 3 rows per
class or combo. For discovery, compare sessions with `help:shortcuts_opened`
against those without, joined on `$session_id`.

## 5.6 Searches that found nothing (90 days)

Unexecuted sketch.

```sql
SELECT
    properties.surface AS surface,
    properties.query_len AS query_len,
    count() AS empty_searches,
    count(DISTINCT distinct_id) AS people
FROM events
WHERE event = 'search:no_results'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 90 DAY
GROUP BY surface, query_len
ORDER BY surface, indexOf(['1', '2-3', '4-8', 'gte9'], query_len)
```

There is no event for a search that found something, so this is a count, not
a rate. For a rate per session, divide by sessions from `app:friction_summary`
and read `search_empty` there for the uncapped total.

## 5.7 Panel, mode and camera thrash (90 days)

Unexecuted sketch.

```sql
SELECT
    event,
    coalesce(properties.surface, properties.kind_mix) AS surface_or_kind,
    coalesce(properties.switches, properties.gestures) AS size,
    count() AS thrashes,
    count(DISTINCT distinct_id) AS people
FROM events
WHERE event IN ('nav:thrash', 'camera:thrash')
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 90 DAY
GROUP BY event, surface_or_kind, size
ORDER BY event, people DESC
```

A thrash is a guess at "looking for something", not a measured failure.
Read `camera:thrash` beside `device:profile` `frame_rate_bucket`: a slow
viewport makes people drag more.

# Bus friction events: refusals, undos and agent turns

Four passive events that never move `action_count_bucket`. Every property is a
closed value checked by `src/analytics-strict.js`; a value outside its set is
dropped, not coerced. None carries prompt text, tool names, messages, object
names or any id other than the random 32-hex `turn_id` that `agent:turn_*`
already uses. Exclude `internal_qa = true` with
`JSONExtractRaw(properties, 'internal_qa') != 'true'`.

## Event contract

Count bucket: `0`, `1`, `2`, `3`, `4-5`, `6-10`, `gte11` (the
`app:friction_summary` vocabulary). Long bucket: `lt10s`, `10-30s`,
`30-60s`, `1-2m`, `2-5m`, `gte5m`. Age bucket: `lt2s`, `2-10s`, `10-60s`,
`gte60s`.

| Event | Property | Values | Meaning |
| --- | --- | --- | --- |
| `studio:refused` | `code` | a code from `src/studio-error-codes.js`, else `other` | Why the Studio refused the command |
| | `origin` | `ui`, `agent` | The user's control, or the agent or an MCP client |
| | `phase` | `admission`, `commit` | Refused before any change, or after the command started changing |
| | `group` | `object`, `shot`, `cast`, `scene`, `motion`, `edit`, `task`, `agent`, `other` | The command's family |
| | `command` | a declared action or bus control id | Absent for an id the caller made up (then `rule` is `unknown_action`) or a build before #975 |
| | `rule` | `type`, `unknown_field`, `missing`, `items`, `unique`, `format`, `enum`, `range`, `variant`, `unknown_action`, `spec`, `recipe`, `check`, `unclassified` | `INVALID_ARGUMENT` only (#1042): which kind of check failed |
| | `field` | schema path, list positions as `[]` | `INVALID_ARGUMENT` only, when known: `$.args.framing.intent.size`, `$.args.spec.keys`, `$.args.recipe.parts[].size` |
| `edit:undone` | `age` | age bucket | Time since the undone edit was made; present only when `result = done` and the age is known |
| | `kind` | `pose`, `camera`, `object`, `shot`, `prompt`, `agent_turn`, `ik_preview`, `other` | `agent_turn` is the agent's whole turn; `ik_preview` is an un-applied IK drag |
| | `via` | `key`, `menu`, `button` | How the user asked for the undo |
| | `result` | `done`, `noop`, `refused` | `noop`: nothing to undo |
| `agent:turn_summary` | `turn_id` | 32-hex | Joins `agent:turn_*` |
| | `outcome` | `succeeded`, `failed`, `cancelled` | |
| | `wall`, `first_tool` | long bucket | Turn length; time to the first tool call (absent without tools) |
| | `tool_calls`, `tool_failed`, `refused` | count bucket | Tool calls, failed tool calls, tool calls the Studio refused |
| | `stale_retry` | count bucket | Commands the sidecar re-sent once after a stale revision or a busy gesture |
| | `drafts` | count bucket | Motion compiles in the turn |
| | `refusal_top` | a refusal code, or `none` | The most frequent refusal code in the turn |
| | `authored` | bool | The turn changed the scene |
| | `qa_first`, `qa_last` | `clean`, `problems` | QA of the first and last draft; absent without drafts |
| | `qa_trend` | `improved`, `flat`, `worse`, `na` | `na` with fewer than 2 drafts |
| | `stuck` | bool | The compiler's stop rule fired |
| | `cancel_phase` | `before_tool`, `during_tool`, `after_tool`, `na` | When a cancelled turn stopped |
| `agent:post_turn_edit` | `turn_id` | 32-hex | Joins `agent:turn_summary` |
| | `edited` | bool | The user made at least one edit gesture in the window |
| | `pose`, `camera`, `object`, `shot`, `prompt_block` | count bucket | The user's edit gestures by group; `prompt_block` counts edits to a take's prompt and take fields. One continuous drag is one gesture |
| | `first_delay` | long bucket | Time to the first edit; only when `edited` is true |

Caps and windows:

- `studio:refused`: at most 3 per (`code`, `command` or `group`, `field` or `rule`, `origin`) per session.
  The rest are counted only in `app:friction_summary` `refusals_ui` /
  `refusals_agent`, so rank codes with these rows but total refusals with the
  summary. A cancel the caller asked for (`CANCELLED`) is not a refusal.
- `edit:undone`: user undos only (agent undos are not counted); at most 20
  per session.
- `agent:turn_summary`: one per agent turn.
- `agent:post_turn_edit`: one per agent turn. The window is 120 s after the
  turn ended, closed early when the next turn starts or the page closes.

Caveats:

- Builds before this release have no rows: their refusals, undos and turn
  summaries are **unknown, not 0**. Compare only sessions from builds that
  send these events.
- Task-mode turns always report `drafts: "0"` and `qa_trend: "na"`: their
  compiles run inside tasks, which carry no turn id
  (`bin/agent/studio-turn-transaction.mjs`, `bin/agent/studio-task-routes.mjs`).
  Read `drafts` and `qa_*` only for plain Studio turns.
- `outcome` is the sidecar's verdict. A turn in which a tool call was refused but
  the model then answered can read `succeeded`; use `refused` and
  `tool_failed` for the refusal itself.
  From this release `agent:turn_succeeded` itself carries `authored` (bool:
  the turn changed the scene) and `refused_bucket` (`0`, `1-2`, `gte3`: tool
  calls the Studio refused), so a success that changed nothing after refusals
  can be split out without a join (2.10). Older builds send neither: unknown,
  not "changed".
- `agent:post_turn_edit` counts the user's edits as the command bus records
  them: UI-origin commands that changed the scene, one receipt each (a drag
  commits once). The live bone-drag preview is not a receipt; its commit is.
- A bucket is a range. Count turns or sessions per bucket; never sum or
  average the bucket labels.
- Data volume is about 120 sessions in 90 days. Read every share beside its
  count; a row can hold a handful of turns.

The queries below are **unexecuted sketches**: they have not been run
against production data. Check the column types (booleans arrive as JSON
`true`/`false`, so they are compared through `JSONExtractRaw`) on the first
run.

## 2.2 Tool calls per turn by outcome (90 days)

```sql
SELECT
    properties.outcome AS outcome,
    properties.tool_calls AS tool_calls,
    count() AS turns,
    round(count() / sum(count()) OVER (PARTITION BY outcome), 3) AS share_of_outcome
FROM events
WHERE event = 'agent:turn_summary'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 90 DAY
GROUP BY outcome, tool_calls
ORDER BY outcome, indexOf(['0', '1', '2', '3', '4-5', '6-10', 'gte11'], tool_calls)
```

## 2.3 Refusal code ranking (90 days)

```sql
SELECT
    properties.code AS code,
    properties.origin AS origin,
    count() AS refusals,
    count(DISTINCT $session_id) AS sessions,
    code IN ('INVALID_ARGUMENT', 'STALE_SCENE', 'TARGET_BUSY', 'UNCERTAIN_APPLY') AS watched
FROM events
WHERE event = 'studio:refused'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 90 DAY
GROUP BY code, origin
ORDER BY refusals DESC
```

`watched` marks the four codes to read first: `INVALID_ARGUMENT` (the agent or
the user sent a bad argument), `STALE_SCENE` (the command was built against an
older scene revision), `TARGET_BUSY` (another gesture held the target) and
`UNCERTAIN_APPLY` (the Studio could not confirm the change landed). The
per-session cap flattens frequent codes, so `refusals` is a lower bound; read
`sessions` for reach. Split by `phase` to see refusals after a change started.

Which field the agent gets wrong, per command (#1042):

```sql
SELECT
    properties.command AS command,
    properties.rule AS rule,
    properties.field AS field,
    count() AS refusals,
    uniq(distinct_id) AS users
FROM events
WHERE event = 'studio:refused'
  AND properties.code = 'INVALID_ARGUMENT'
  AND properties.origin = 'agent'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 14 DAY
GROUP BY command, rule, field
ORDER BY refusals DESC
```

`command` empty with `rule` `unknown_action` is an action id the registry does
not declare (the old "command not reported" bucket). `rule` `spec` is a motion
spec the compiler refused (`field` is its top-level spec field), `recipe` a
sculpt recipe, `check` a refusal a command raised itself and `unclassified` a
plain error without a code.

## 2.7 What people fixed after the agent (90 days)

Share of turns the user edited afterwards, by turn outcome:

```sql
SELECT
    s.outcome AS outcome,
    count() AS turns,
    countIf(JSONExtractRaw(p.properties, 'edited') = 'true') AS edited_turns,
    round(edited_turns / turns, 3) AS edited_share
FROM (
    SELECT properties.turn_id AS turn_id, properties.outcome AS outcome
    FROM events
    WHERE event = 'agent:turn_summary'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 90 DAY
) AS s
INNER JOIN (
    SELECT properties.turn_id AS turn_id, properties AS properties
    FROM events
    WHERE event = 'agent:post_turn_edit'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 90 DAY
) AS p ON s.turn_id = p.turn_id
GROUP BY outcome
ORDER BY turns DESC
```

Which groups people touched: count edited turns per group and bucket. Do not
sum the bucket labels.

```sql
SELECT
    grp,
    bucket,
    count() AS edited_turns
FROM (
    SELECT
        arrayJoin([
            ('pose', toString(properties.pose)),
            ('camera', toString(properties.camera)),
            ('object', toString(properties.object)),
            ('shot', toString(properties.shot)),
            ('prompt_block', toString(properties.prompt_block))
        ]) AS pair,
        pair.1 AS grp,
        pair.2 AS bucket
    FROM events
    WHERE event = 'agent:post_turn_edit'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND JSONExtractRaw(properties, 'edited') = 'true'
      AND timestamp >= now() - INTERVAL 90 DAY
)
GROUP BY grp, bucket
ORDER BY grp, indexOf(['0', '1', '2', '3', '4-5', '6-10', 'gte11'], bucket)
```

Read `edited_turns` with `bucket != '0'` per group as "turns where the user
fixed this group". `first_delay` by bucket shows how soon they started.

## 2.8 Agent result undone as a whole (90 days)

```sql
SELECT
    u.age AS age,
    u.undos AS whole_turn_undos,
    a.applied AS applied_turns,
    round(u.undos / a.applied, 3) AS undo_per_applied
FROM (
    SELECT properties.age AS age, count() AS undos
    FROM events
    WHERE event = 'edit:undone'
      AND properties.kind = 'agent_turn'
      AND properties.result = 'done'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 90 DAY
    GROUP BY age
) AS u
CROSS JOIN (
    SELECT count() AS applied
    FROM events
    WHERE event = 'agent:result_applied'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 90 DAY
) AS a
ORDER BY indexOf(['lt2s', '2-10s', '10-60s', 'gte60s'], age)
```

The denominator counts every applied turn, including builds without
`edit:undone`; restrict both sides to the same builds before reading the
ratio. A fast `lt2s` undo reads as "rejected on sight"; `gte60s` as "kept for
a while, then dropped". The 20-per-session cap rarely binds for whole-turn
undos, but it applies.

## 2.9 Turn length and first-tool delay by outcome (90 days)

```sql
SELECT
    properties.outcome AS outcome,
    properties.wall AS wall,
    count() AS turns,
    round(count() / sum(count()) OVER (PARTITION BY outcome), 3) AS share_of_outcome
FROM events
WHERE event = 'agent:turn_summary'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 90 DAY
GROUP BY outcome, wall
ORDER BY outcome, indexOf(['lt10s', '10-30s', '30-60s', '1-2m', '2-5m', 'gte5m'], wall)
```

For `first_tool`, swap `wall` for `first_tool` and add
`AND JSONHas(properties, 'first_tool')`: turns without a tool call have no
`first_tool`, and counting them as `lt10s` would hide them. Read
`cancel_phase` beside the `cancelled` rows to see whether people gave up
waiting for the first tool (`before_tool`) or mid-run.

## 2.10 Successes that changed nothing (90 days)

A `succeeded` turn with `authored = false` after at least one refusal is a
turn that told the user "done" and left the scene as it was. Before this
field, 67 of 119 such successes (56%) were this kind and still counted as
success.

```sql
SELECT
    properties.refused_bucket AS refused_bucket,
    countIf(JSONExtractRaw(properties, 'authored') = 'false') AS changed_nothing,
    count() AS succeeded,
    round(changed_nothing / succeeded, 3) AS changed_nothing_share
FROM events
WHERE event = 'agent:turn_succeeded'
  AND JSONHas(properties, 'refused_bucket')
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 90 DAY
GROUP BY refused_bucket
ORDER BY indexOf(['0', '1-2', 'gte3'], refused_bucket)
```

# Click friction (ui:rage_click, ui:dead_click)

One capture-phase `pointerdown` listener on the Studio shell (`src/click-friction.js`,
installed by `src/shell/StudioShell.jsx`). The primary controls carry `data-fid` from
one closed list (`src/analytics-controls.js`); any other button, tab, menu item or
link reports `other`. Clicks into `input`, `textarea`, `select`, `contenteditable`
and during IME composition are ignored outright. Both events are passive, and both
always bump `app:friction_summary` `rage_clicks` / `dead_clicks`, past their caps too.
Builds before this release have no rows (**unknown, not 0**).

Real pointer input on a natively `disabled` button still reaches a document
capture-phase `pointerdown` listener (Chrome 155, measured; `mousedown` and
`click` do not), so disabled controls need no `aria-disabled` rewrite to be seen.

| Event | Properties | Rule |
| --- | --- | --- |
| `ui:rage_click` | `control`, `clicks` (`3`, `4-5`, `gte6`), `changed` (bool) | 3 or more `pointerdown`s on one control within 1 s of the first and 24 px of where it began. `changed`: a command-bus receipt or any DOM change in the shell after the first click. 2 per control per session, 10 s cooldown per control |
| `ui:dead_click` | `control`, `reason` | `aria_disabled`: the control or an ancestor is `disabled` / `aria-disabled="true"`. `refused`: a command-bus refusal within 500 ms. `no_effect`: no receipt and no DOM change within 500 ms (closed-list controls only). 2 per control per session |

`changed` and `no_effect` read DOM mutations, so during playback (the playhead
moves the DOM) a click always reads as having changed something: dead clicks are
undercounted while playing. Keyboard refusals (mode keys) are `shortcut:*`, not
clicks.

## 5.1 Rage-clicked controls (30 days)

Unexecuted sketch.

```sql
SELECT properties.control AS control, count() AS bursts, uniq(distinct_id) AS people,
    countIf(JSONExtractRaw(properties, 'changed') = 'false') AS unchanged,
    round(100.0 * unchanged / nullIf(bursts, 0), 1) AS unchanged_pct
FROM events
WHERE event = 'ui:rage_click'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
GROUP BY control
ORDER BY bursts DESC
```

A high `unchanged_pct` is a control that looks broken: people hammer it and nothing responds.

## 5.2 Dead clicks (30 days)

Unexecuted sketch.

```sql
SELECT properties.control AS control, properties.reason AS reason, count() AS clicks, uniq(distinct_id) AS people
FROM events
WHERE event = 'ui:dead_click'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
GROUP BY control, reason
ORDER BY clicks DESC
```

`aria_disabled` on a primary control is people trying something the UI does not
explain; read it beside that control's `title` or disabled-reason text.

# Motion drafts (motion:draft_compiled)

One passive event per `motion.compile` draft, fired on the main thread right
after the draft is published (`src/commands/motion3.js`, `src/motion-draft-telemetry.js`).
The compile itself runs in a worker; one command is one draft is one event.
Probe compiles (`install: "never"`) publish a draft too, so they count.
At most 50 per session; `app:friction_summary.compiles` is the uncapped total.
Builds before this release have no rows (**unknown, not 0**).

## Event contract

| Property | Values | Source |
| --- | --- | --- |
| `draft_index` | count bucket | The draft's number for its character since the agent turn started (`src/agent-progress.js` `n`, from 1) |
| `qa_clean` | bool | No QA problems (`qaProblems`, `src/qa-label.js`) |
| `qa_problems` | count bucket | QA problems (groups), the number people read |
| `qa_frames` | `0`, `1-10`, `11-50`, `51-200`, `gte201` | `qa.total`: frame-level issues, one per frame per problem; not distinct frames |
| `compile` | `lt50`, `50-150`, `150-500`, `500-2000`, `gte2000` ms | The whole draft: `ms.repair` (the repair loop's wall time, every candidate) when repair ran, else `ms.total` (search, QA and observation included) |
| `installed` | bool | The draft (or the best take so far) was installed on the character |
| `stuck` | bool | The stop rule fired (`repair-watch.js`) |
| `repaired` | bool | Repair ran (`repair` asked) |
| `searched` | bool | A `{range}` parameter search ran |
| `adjusted` | bool | The compiler adjusted the spec (lenient notes) |
| `frames` | `lt30`, `30-120`, `121-480`, `gte481` | Take length |

There is no `qa_ms`. The pipeline runs QA inside the compile step
(`src/motion3/pipeline.js` `keptRetime`), and its `ms.qa` times the
observation pass after it, so no honest QA-only duration exists.

## 2.5 QA clean rate by draft index (90 days)

Unexecuted sketch.

```sql
SELECT
    properties.draft_index AS draft_index,
    count() AS drafts,
    countIf(JSONExtractRaw(properties, 'qa_clean') = 'true') AS clean,
    round(100.0 * clean / nullIf(drafts, 0), 1) AS clean_pct,
    countIf(JSONExtractRaw(properties, 'stuck') = 'true') AS stuck
FROM events
WHERE event = 'motion:draft_compiled'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 90 DAY
GROUP BY draft_index
ORDER BY indexOf(['0', '1', '2', '3', '4-5', '6-10', 'gte11'], draft_index)
```

Read `clean` beside `drafts`: a later index has fewer drafts, and a turn that
stops at its first clean draft never reaches the next row.

## 2.6 Compile time distribution (90 days)

Unexecuted sketch.

```sql
SELECT
    properties.compile AS compile_ms,
    properties.frames AS frames,
    count() AS drafts,
    countIf(JSONExtractRaw(properties, 'searched') = 'true') AS searched,
    countIf(JSONExtractRaw(properties, 'repaired') = 'true') AS repaired
FROM events
WHERE event = 'motion:draft_compiled'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 90 DAY
GROUP BY compile_ms, frames
ORDER BY indexOf(['lt50', '50-150', '150-500', '500-2000', 'gte2000'], compile_ms), frames
```

A search or a repair compiles many candidates inside one draft, so split by
`searched` and `repaired` before reading a slow bucket.

# Motion tool runs (motion:run_finished)

One passive event per run of the 3.3 motion tool (`motion` with a request,
`bin/agent/motion-door.mjs`), sent by the tool when the run settles
(`bin/agent/motion-telemetry.mjs`), never from the engine under `src/lowvis/`.
It rides the turn's sidecar frames, so `turn_id` is the same id as the
`agent:turn_*` events of that turn. A call without a request (the refit), the
direct motion key (`COZYCLAY_MOTION_DIRECT`) and the old motion engine send
none. From 3.3.7 a motion that outlives its turn (the turn was stopped and a
later turn collects it) and a motion run inside a task of task mode are sent
too: each goes with a turn of the same conversation the page follows (the
coordinator's or the user's turn running at that moment, else the next one),
under that turn's `turn_id`, with `ran_in` `after_turn` or `task`. So for
`ran_in` other than `turn`, `turn_id` names the turn that carried the row, not
the turn or task that ran the motion: count runs, do not join them to that
turn's outcome. Only a turn that runs on the agent's own loop carries rows: a
turn refused before its run, or handed to a motion engine's own model key,
carries none, and the row waits for the next one. The sidecar holds at most 8
such rows per conversation (64 conversations, the newest kept) until a turn
comes. Lost (**unknown, not 0**): rows still waiting when the process ends,
and a row handed to a turn the page no longer measures (the user stopped it
in that moment, or the panel was reloaded during it).
Before 3.3.7 neither was counted (`agent:tool_executed` of a task run is still
not). A motion that was kept out and is installed later on request stays the
one `refused` row of its run. Builds before #1414 have no rows.

## Event contract

| Property | Values | Source |
| --- | --- | --- |
| `turn_id` | 32 hex | The agent turn the run started in |
| `outcome` | `ok`, `refused`, `failed`, `cancelled` | `ok`: the clip was installed. `refused`: nothing was installed (the run answered `installed: false`) or the Studio refused the install. `failed`: the run threw any other error (the model or the proxy failed, or an error with no class). `cancelled`: stopped on request |
| `reason` | `kept`, `scene`, `studio`, `upstream`, `aborted`, `other` | Absent on `ok`. `kept`: the run's "kept out" answer (the writer compiled none, its report said `Install: no`, the motion already plays); `scene`: kept out because another scene was open; `studio`: the Studio refused the install (code `studio`); `upstream`: the model or the proxy failed (code `upstream`); `aborted`: stopped (code `aborted`, or a stop before the install); `other`: any other error |
| `duration` | `lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m`, `gte5m` | Wall time of the run, from the call to its answer |
| `frames` | `lt30`, `30-120`, `121-480`, `gte481` | Clip length; absent when the run compiled no clip |
| `characters` | `0`, `1`, `2`, `3`, `4-5`, `6-10`, `gte11` | Characters the installed clip animated; `0` when nothing was installed; absent when the run threw |
| `compiles` | `0`, `1`, `2`, `3`, `4-5`, `6-10`, `gte11` | 3.3.7. The writer's compiles (`motion-run.mjs` answer `compiles`); absent when the run threw |
| `model_calls` | as `compiles` | 3.3.7. The writer's model calls (`counts.modelCalls`); absent when the run threw or kept no counts |
| `rows_left` | as `compiles` | 3.3.7. The engine's rows the writer's last compile that went through left: the rows it told the writer plus those past the bound (`calls.shots[].rows.told + unlisted`); absent without such a compile |
| `missing_reported` | `true`, `false` | 3.3.7. The writer's Missing line named something (not `none`, `nothing`, `-`); absent when the run threw |
| `edit` | `true`, `false` | 3.3.7. The run changed a kept motion (the answer's `kept`) rather than writing a new one; absent when the run threw |
| `ran_in` | `turn`, `task`, `after_turn` | 3.3.7. `turn`: the turn of `turn_id`; `task`: a task agent's run, carried by a turn of its conversation; `after_turn`: it ended after its turn, carried by the conversation's turn running then or the next |

## Motion requests by outcome (30 days)

Unexecuted sketch.

```sql
SELECT
    properties.outcome AS outcome,
    coalesce(properties.reason, '-') AS reason,
    properties.duration AS duration,
    count() AS runs
FROM events
WHERE event = 'motion:run_finished'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
GROUP BY outcome, reason, duration
ORDER BY outcome, reason, indexOf(['lt10s', '10-30s', '30-60s', '1-2m', '2-5m', 'gte5m'], duration)
```

Runs, not turns: one turn can run the tool more than once. Join to the turn by
`turn_id` (for example to `agent:turn_succeeded`) to read whether a turn that
asked for a motion got a clip.

# Model-connect funnel

The connect stage goes opened → started → finished(ok) → first prompt → first
succeeded turn, split by provider (`src/workflow/connect-telemetry.js`). The
connect UI needs the local sidecar: on a hosted build the panel stays offline,
so these events never fire there (npm only, decision 5). All four are passive.
Builds before this release have no rows (**unknown, not 0**).

## Event contract

| Event | Properties | Fired |
| --- | --- | --- |
| `agent:connect_opened` | `entry`: `first_run`, `failure_card`, `signed_out`, `menu`, `other` | The menu's Connect a model, the signed-out card's other-provider button, or a refused key's Log in again. The signed-out card reads `first_run` until this browser profile has connected once. 5 per session |
| `agent:connect_started` | `provider`, `method` (`oauth`, `api_key`, `chatgpt`) | A provider's login button, or Sign in with ChatGPT. One per attempt |
| `agent:connect_finished` | `provider`, `method`, `outcome`, `step`, `duration` (lt10s … gte5m), `reason` (not-ok only, when known) | One per attempt, see below |
| `agent:model_changed` | `provider`, `after_failure` (bool) | The model list. 10 per session |
| `agent:connect_tested` | `provider`, `result` (`ok`, `key_rejected`, `unreachable`, `model_not_found`, `rate_limited`, `timeout`, `other`) | The automatic test after a key or address login finishes, a model picked for a key/address provider, or Test connection on a connected row. 20 per session |

`provider` is one of the ten providers CozyClay configures itself
(`bin/agent/providers.mjs` `PROVIDERS`) or `other`. The login list offers
pi's whole catalogue (45 providers measured at this release), so most rows
of a long tail read `other`.

`outcome`:
- `ok`: the flow reached done and connected (ChatGPT: the panel became ready).
- `failed`: the flow ended with an error, or the login could not start.
- `cancelled`: the user pressed Cancel inside a running flow.
- `abandoned`: the panel was closed or left mid-flow, or another attempt
  began. Before #1044 a ChatGPT sign-in that came back without a session was
  also `abandoned`; from #1044 the sidecar names why the wait ended, and that
  attempt reads `failed` with a `reason`.

`reason` (from #1044, on `failed`, `cancelled` and `abandoned` when known):
`timeout` (the 10-minute wait ran out), `callback_error` (the sign-in page
came back refused, or the code exchange failed), `port_busy` (no callback
port was free), `user_closed` (Cancel, or the login list closed), `other`.
Split `failed`/`waiting` by it to see which one to fix.

`step` is how far the attempt got: `list` (it never started a flow),
`waiting` (the flow ran), `prompt` (it was asking for a key, an address or a
code), `done`.

`agent:connect_tested.result` is what one small real request on a key or
address connection came back with (list the models, then one token, 15 s):
`ok`, `key_rejected` (401/403, or an invalid-key 400), `unreachable` (no
answer, or the address has no models list), `model_not_found` (the server
does not serve that model), `rate_limited` (429, 402 or a quota refusal),
`timeout`, `other`. Unexecuted sketch, the share of tests that fail by
provider and reason:

```sql
SELECT properties.provider AS provider, properties.result AS result, count() AS tests,
    uniq(distinct_id) AS users
FROM events
WHERE event = 'agent:connect_tested' AND timestamp > now() - INTERVAL 30 DAY
GROUP BY provider, result
ORDER BY provider, tests DESC
```

## 4.1 Connect funnel by provider (30 days)

Unexecuted sketch. Steps are per `distinct_id`, in order, within 7 days.

```sql
WITH firsts AS (
    SELECT distinct_id,
        minIf(timestamp, event = 'agent:connect_opened') AS opened_at,
        minIf(timestamp, event = 'agent:connect_started') AS started_at,
        argMinIf(properties.provider, timestamp, event = 'agent:connect_started') AS provider,
        minIf(timestamp, event = 'agent:connect_finished' AND properties.outcome = 'ok') AS connected_at,
        minIf(timestamp, event = 'agent:turn_requested') AS prompted_at,
        minIf(timestamp, event = 'agent:turn_succeeded') AS succeeded_at
    FROM events
    WHERE event IN ('agent:connect_opened', 'agent:connect_started', 'agent:connect_finished', 'agent:turn_requested', 'agent:turn_succeeded')
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 30 DAY
    GROUP BY distinct_id
)
SELECT provider,
    countIf(opened_at > 0) AS opened,
    countIf(started_at > 0) AS started,
    countIf(connected_at > started_at AND connected_at < started_at + INTERVAL 7 DAY) AS connected,
    countIf(prompted_at > connected_at AND connected_at > 0) AS prompted,
    countIf(succeeded_at > prompted_at AND prompted_at > connected_at AND connected_at > 0) AS succeeded
FROM firsts
GROUP BY provider
ORDER BY started DESC
```

## 4.2 Where attempts stop (30 days)

Unexecuted sketch.

```sql
SELECT properties.method AS method, properties.outcome AS outcome, properties.step AS step,
    count() AS attempts, uniq(distinct_id) AS people
FROM events
WHERE event = 'agent:connect_finished'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
GROUP BY method, outcome, step
ORDER BY attempts DESC
```

## 4.3 Connected, then the key was refused (30 days)

Unexecuted sketch. A connect that reads `ok` followed, within that person's
next three turn outcomes, by `agent:turn_failed` with `failure_code = 'key_refused'`.
A wrong key still reads `ok` at connect time, because providers do not verify
a key until the first request.

```sql
WITH connects AS (
    SELECT distinct_id, timestamp AS connected_at, properties.provider AS provider
    FROM events
    WHERE event = 'agent:connect_finished' AND properties.outcome = 'ok'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 30 DAY
),
outcomes AS (
    SELECT c.distinct_id, c.provider, c.connected_at, e.event, e.properties.failure_code AS failure_code,
        row_number() OVER (PARTITION BY c.distinct_id, c.connected_at ORDER BY e.timestamp) AS n
    FROM connects AS c
    INNER JOIN events AS e ON e.distinct_id = c.distinct_id
    WHERE e.event IN ('agent:turn_succeeded', 'agent:turn_failed', 'agent:turn_cancelled')
      AND e.timestamp > c.connected_at
      AND JSONExtractRaw(e.properties, 'internal_qa') != 'true'
)
SELECT provider, uniq(distinct_id, connected_at) AS connects_with_turns,
    uniqIf((distinct_id, connected_at), event = 'agent:turn_failed' AND failure_code = 'key_refused' AND n <= 3) AS key_refused_within_3
FROM outcomes
GROUP BY provider
ORDER BY connects_with_turns DESC
```

## 4.4 Model changes after a failure (30 days)

```sql
SELECT properties.provider AS provider, JSONExtractRaw(properties, 'after_failure') AS after_failure, count() AS changes
FROM events
WHERE event = 'agent:model_changed'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
GROUP BY provider, after_failure
ORDER BY changes DESC
```

# Agent prompts (agent:prompt_sent)

One passive event per prompt the user sends to the agent, with the same
`turn_id` as that turn's `agent:turn_requested` (`src/workflow/prompt-telemetry.js`,
emitted from `src/workflow/agent-turn-telemetry.js` when the turn starts). A send
the store refuses (empty, already streaming) is no event. Builds before this
release have no rows (**unknown, not 0**).

| Property | Values | Source |
| --- | --- | --- |
| `provider` | the ten configured ids or `other` | the model chosen in the panel (`provider/id`) |
| `via` | `typed`, `retry_button`, `regenerate`, `chip`, `supervisor` | the composer; Retry on a failed turn, a step list or the paused card; an image's Regenerate; a suggestion chip sent unedited; a supervisor note's Send |
| `prompt_len` | `1-20`, `21-80`, `81-240`, `gte241` characters | the trimmed prompt |
| `compose_ms` | long bucket | first keystroke (or chip) into the draft to send; typed and chip prompts only. A pasted prompt reads near `lt10s` |
| `similarity` | `first`, `same` (Jaccard >= 0.9), `near` (>= 0.5), `different` | word sets in the browser: lowercase, split on non-letters/digits; no stemming, no dictionary |
| `gap` | long bucket or `first` | since the previous turn ended |
| `prev_outcome` | `succeeded`, `failed`, `cancelled`, `none` | the previous turn's terminal event |
| `turn_index` | count bucket from `1` | turns this page load |
| `attached`, `task_mode` | bool | an image or the current frame attached; the send went to the task route |

`task_mode` is always `false` from 3.3.4 on: Task mode is disabled and its switch hidden (#1382); the property stays for the dashboards.

Only `prompt_len` and `similarity` are derived from the text; neither the text
nor its words leave the device (see `docs/privacy.md`).

## 2.4 Retry-loop share (30 days)

Unexecuted sketch. A retry loop is a prompt that repeats or nearly repeats the
previous one after that one failed or was cancelled.

```sql
SELECT
    count() AS prompts,
    countIf(properties.similarity IN ('same', 'near') AND properties.prev_outcome IN ('failed', 'cancelled')) AS retry_loop,
    round(100.0 * retry_loop / nullIf(countIf(properties.prev_outcome != 'none'), 0), 1) AS retry_loop_pct_of_followups,
    countIf(properties.via = 'retry_button') AS retry_button,
    countIf(properties.similarity IN ('same', 'near') AND properties.prev_outcome IN ('failed', 'cancelled') AND properties.via = 'typed') AS retyped_retry
FROM events
WHERE event = 'agent:prompt_sent'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
```

The denominator is prompts that follow a turn (`prev_outcome != 'none'`); read it
beside the count. `retyped_retry` is a person rewriting rather than pressing Retry.

## D4 4.1: the first-prompt step

In the connect funnel (4.1 above), the "first prompt" step can read
`agent:prompt_sent` instead of `agent:turn_requested`: the same turn, with its
provider. Hosted builds have no sidecar and send neither.

# Update notice (update:*)

The in-Studio update notice on npm launches (`src/update/`). The Studio asks
its own launcher (`GET /__cozyclay/update`), and the launcher answers from its
cached registry check. A global install whose folder npm can write gets
**Update now**, which runs `npm install -g cozyclay@<version>`, then
**Restart now**, which hands the launcher to the installed version on the
same port (macOS and Linux). Every other global install gets a command to
copy. Windows one-click stays off by design (`canSelfUpdate` is false on
win32), so a Windows install always gets the copy command. npx gets "run
`npx cozyclay` again". All four events are passive. Builds before this release have no rows
(**unknown, not 0**). The first build that can show the notice is the one
after the build that ships it.

## Event contract

| Event | Properties | Fired |
| --- | --- | --- |
| `update:notice_shown` | `kind` (`global`, `npx`), `behind` (`patch`, `minor`, `major`) | The chip first appears in a session. Once per session |
| `update:clicked` | `action` (`update_now`, `copy_command`, `later`, `dismiss`, `release_notes`, `restart`), `kind` | Each button on the chip or the dialog. 10 per session |
| `update:finished` | `outcome` (`ok`, `failed`), `error_class` (`none`, `permission`, `network`, `node_version`, `npm_missing`, `other`), `duration` (lt10s … gte5m) | Polling sees the install end (`restart_needed` or `failed`). Once per install, 3 per session |
| `update:restarted` | `outcome` (`ok`, `timeout`) | **Restart now** ends in the tab that pressed it: the launcher answers with the installed version (`ok`) or 30 s pass (`timeout`). Once per session |

`behind` compares the running version with the newest release: a different
major, else a different minor, else patch. A tab closed while npm runs loses
its `update:finished` (the launcher never calls PostHog itself).
`error_class` reads npm's `npm error code` line: `permission` (EACCES,
EPERM), `network` (ENOTFOUND, ETIMEDOUT, ECONNREFUSED, ECONNRESET, EAI_AGAIN),
`node_version` (EBADENGINE), `npm_missing` (npm not on PATH), `other`.
`update:restarted` leaves just before the reload, so a reload that wins the
race can lose an `ok` row (**unknown, not 0**). Other tabs follow the restart
over the BroadcastChannel and send nothing.

## 6.1 Update funnel (30 days)

Unexecuted sketch. Steps are per `distinct_id`. The last step is a later
session whose `app_version` is newer than the one that showed the notice.

```sql
WITH shown AS (
    SELECT distinct_id,
        min(timestamp) AS shown_at,
        argMin(properties.kind, timestamp) AS kind,
        argMin(properties.app_version, timestamp) AS shown_version
    FROM events
    WHERE event = 'update:notice_shown'
      AND JSONExtractRaw(properties, 'internal_qa') != 'true'
      AND timestamp >= now() - INTERVAL 30 DAY
    GROUP BY distinct_id
), steps AS (
    SELECT e.distinct_id,
        minIf(e.timestamp, e.event = 'update:clicked' AND e.properties.action = 'update_now') AS clicked_at,
        minIf(e.timestamp, e.event = 'update:finished' AND e.properties.outcome = 'ok') AS installed_at,
        minIf(e.timestamp, e.event = 'app:session_started' AND e.properties.app_version != s.shown_version) AS upgraded_at
    FROM events e
    INNER JOIN shown s ON e.distinct_id = s.distinct_id
    WHERE e.event IN ('update:clicked', 'update:finished', 'app:session_started')
      AND JSONExtractRaw(e.properties, 'internal_qa') != 'true'
      AND e.timestamp >= s.shown_at
    GROUP BY e.distinct_id
)
SELECT s.kind,
    count() AS shown,
    countIf(clicked_at > 0) AS clicked_update_now,
    countIf(installed_at > clicked_at AND clicked_at > 0) AS installed,
    countIf(upgraded_at > s.shown_at) AS running_newer
FROM shown s
LEFT JOIN steps USING (distinct_id)
GROUP BY s.kind
```

`running_newer` counts npx users too: they upgrade by running `npx cozyclay`
again, with no click. `app_version != shown_version` also counts a downgrade
(**rare, assumed**).

## 6.2 Why one-click updates fail (30 days)

```sql
SELECT properties.error_class AS error_class, properties.duration AS duration, count() AS installs
FROM events
WHERE event = 'update:finished' AND properties.outcome = 'failed'
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
  AND timestamp >= now() - INTERVAL 30 DAY
GROUP BY error_class, duration
ORDER BY installs DESC
```

# Capsule-figure and new-project events (issue #653)

Counts only. None of these events carries a character name, an id, a prompt,
an image or a position (`DENIED_PROPERTY_KEYS` and the closed value sets in
`sanitizeProps` drop anything else).

## Event contract

| Event | Properties | Meaning |
| --- | --- | --- |
| `scene:created` | `scene_source`, `cast_style` | `cast_style` is `rig`, `capsule` or `hybrid`, sent with `scene_source: new_project` only. Rows from older builds can also carry `previs_mode` |
| `cast:proxy_added` | `surface` | `assets` (Capsule figure tile), `agent` (Studio Agent or another non-UI command) or `mcp` (`add_character` live tool) |

## Capsule figures by surface, and new projects by cast style (7 days)

```sql
SELECT
    event,
    if(event = 'cast:proxy_added', properties.surface, properties.cast_style) AS value,
    count() AS events
FROM events
WHERE event IN ('cast:proxy_added', 'scene:created')
  AND timestamp >= now() - INTERVAL 7 DAY
  AND JSONExtractRaw(properties, 'internal_qa') != 'true'
GROUP BY event, value
ORDER BY event, value
```

An empty `value` on `scene:created` is a scene that was not made from the
start screen's new-project path. Undo and redo never emit a second event.
A first open (`src/guest-start.js`) makes its project through the same
`project.new` action, so it also sends `scene_source: new_project` with the
default `cast_style` (`hybrid`), although the author chose nothing there.

# Activation, project save, sculpt runs and landing clicks (issue #1415)

Events and properties the sections above use or that had no entry here. Facts
from the senders; no query is given where none has been run.

## Event contract

| Event | Properties | Fired |
| --- | --- | --- |
| `activation:completed` | `activation_path` (always `export`) | The first blocking-frame PNG export in this browser origin that the UI started (`src/App.jsx`, `trackActivation`). Once per origin: a `localStorage` flag stops repeats, so a new port or browser profile can send it again |
| `project:saved` | `object_count_bucket`, `shot_count_bucket` | Each successful project save (`src/domains/scenes.js` `saveProject`) |
| `sculpt_run` | `outcome` (`done`, `cancelled`, `failed`), `rounds` (0 to 10), `final_iou` (0 to 1, two decimals; absent when the run was never scored), `duration_ms`, `had_target` (true when the run reworked an existing sculpt) | One per finished Sculpt mode run (`src/App.jsx`, `sculptRunTelemetry`) |
| `landing:cta_clicked` | `target` (`app`, `github`, `discord`, `npm`, `copy_npx`, `copy_clone`, `copy_mcp`, `copy_terminal`, `agent_install_doc`, `install_open`, `node_download`, `installer_download`, `copy_installer`) | A call to action pressed on the landing page (`src/site/landing-analytics.js`). The landing page sends only `$pageview` and this event |

## Properties

| Property | Event | Values |
| --- | --- | --- |
| `scenes_touched` | `app:session_ended` | How many `scene:created` and `scene:loaded` events this page load sent, as an exact count capped at 20. From the build after issue #1415 a starter open (`scene_source` `launch` or `starter`) sends one `scene:loaded`; before it the same open also sent a `local` row at the same instant, so older rows count such an open twice |
| `object_count_bucket` | `project:saved` | The scene's object count at save: `0`, `1-3`, `4-10`, `gte11` |
| `shot_count_bucket` | `project:saved` | The shot count at save: `0`, `1-3`, `4-10`, `gte11` |
| `activation_path` | `activation:completed` | `export`, the only path that sends it |
| `action_kind` | `craft:first_action`, `playground:first_action` | `object` (an object added), `cutout` (a cutout added) or `camera_key` (a recorded camera key): the first such action per editor mount |

`app:session_ended.session_id` is a random id made once per page load from the
build after issue #1415. Older rows carry the SDK session id, which the hosted
site keeps across reloads, so one old id can name several page loads. The new
id equals no `$session_id`: it counts page loads and no longer joins a session
end to that session's other events. From the build after issue #1421
`app:session_started` and `app:session_checkpoint` carry the same id, so the
start, the checkpoints and the end of one page load join on `session_id`.

`update_status` on npm rows: the launcher's cached update check when the page is
served; when that is `unknown`, the page asks the launcher while the SDK loads
and every event of the page load, `$pageview` included, carries the launcher's
answer after its registry check has landed. It stays `unknown` only when update
checks are off or the registry never answered (within 4 s). Until the answer
(or the 4 s) no event goes out, so a tab closed inside that wait sends nothing.

# Page telemetry fixes (3.3.7)

Changes to what the Studio page sends, and what they mean for rows. Rows from
3.3.6 and earlier keep the old meaning; split by `app_version` before comparing.

## `scene:loaded` meaning change

Up to 3.3.6, `scene:loaded` left on every scene the page opened, including a
scene another Studio page of the same origin switched to (a second tab, or the
Studio preview inside a Workflow Scene node). Such pages share one scene
document in `localStorage`, and each applies what the others write
(`src/domains/scenes.js` `applyExternalScene`). Applying a document whose
active scene differed opened that scene, sent a row and wrote the document
back at once. Two pages that changed scene at about the same moment could then
hand the document to each other without end, one open and one row per
hand-over.

This is the one cause found for the flood of up to 1,366 rows a minute from one
installation. It was reproduced with the real scene code of two pages over one
storage (`test/bus/verify-scene-loaded-two-tabs.mjs`), not in two browser tabs
and not on an installation that sent the flood, so it is the likely cause, not a
confirmed one. A check on old npm rows, where every page load has its own
`$session_id`: a flooding minute of one `distinct_id` should hold two
`$session_id` values in turn, all with `scene_source = local`.

From 3.3.7:

- A document applied from another page is no longer written back while it is
  applied, and it sends no `scene:loaded` (that page did not open a scene). The
  page's ordinary save still writes the document 400 ms later.
- `scene:loaded` is one open by a person or the agent: a scene switch, a new or
  duplicated scene, a delete that lands on another scene, a project, starter or
  restored project open, and the agent's or an MCP client's scene load.
- Whatever calls the open, the event cannot flood
  (`src/domains/project-telemetry.js`): the same scene opened again from the
  same `scene_source` within 10 seconds of the last such open is the same open
  (each repeat restarts the 10 seconds), at most 20 rows leave in one minute,
  and at most 200 in one page load. A page load that reaches 200 sends no
  further `scene:loaded`; its later opens are **unknown, not 0**.
- `scene_source` is a closed value: `local`, `starter` or `launch` on
  `scene:loaded`; `startup`, `new_project` or `ui` on `scene:created`. Up to
  3.3.6 the allowlist took any string of up to 32 characters without a space;
  the code sent only these six.
- `app:session_ended.scenes_touched` counts these rows, so it falls for the
  sessions that had two pages open.

## Source checkouts

`docs/privacy.md` says a source checkout sends nothing, but rows with
`install_kind = clone` arrived up to 3.3.6 (the launcher handed the page a
telemetry config for a checkout too). From 3.3.7 the
page itself refuses a launch whose install kind is `clone`
(`resolveAnalyticsRuntime`, `src/analytics.js`): no SDK row, no beacon and no
first-launch acknowledgement, whatever the launcher handed it. So
`install_kind = clone` appears on old rows only.

## Session-end beacons

`app:session_ended`, `app:friction_summary` and `app:session_checkpoint` leave
through `sendBeacon`, not the SDK. Up to 3.3.6 their body had neither
`$process_person_profile: false` (which the SDK adds to every event because of
`person_profiles: "never"`) nor `$session_id`. A beacon row could therefore
make a person profile on its own (some persons had only beacon rows), and no
beacon row joined its session's other rows. From 3.3.7 the beacons carry both, so a beacon makes no person profile and
joins on `$session_id` like every other row; `session_id` (the page-load id)
stays as it was.

## `app:error` kind and source

`describeError` (`src/analytics.js`) always sets `error_kind` and
`error_source`, and no other sender in the page sends `app:error`. The reading
of the code did not find why rows of 3.3.0 to 3.3.6 came without them
(**unverified**). From 3.3.7 the allowlist fills them itself
(`error` and `unknown`) when they are missing or not one of their values, so no
row can leave the page's sender without them. A row with
`error_kind = error`, `error_source = unknown` and no `error_file` is such a
row, or an error with no stack frame: the two cannot be told apart. If rows
without the two keys still arrive from this build on, they do not come from
this sender.

## `update_status` follows the notice

`update_status` was registered once per page load, from the status the
launcher had cached when it served the page. The update notice comes from a
later poll of `GET /__cozyclay/update` (after the first frame, then every 6
hours and on a tab that becomes visible after an hour), and shows only when
that poll says `outdated` (`src/update/update-client.js` `nextUpdateState`). A
release published while the Studio stayed open, or a launcher cache older than
the release, therefore showed the notice while every row of the page load still
said `latest`: those are the old `update:notice_shown` rows with
`update_status = latest`.
From 3.3.7 each poll's status (and `outdated` for the notice
itself) becomes the page's `update_status` for every later row, beacons
included. The notice is never shown, and `update:notice_shown` never sent, for a
poll that says `latest`.

What the code says about the notice-to-click path (no change made):

- `update:notice_shown` is once per page load, not per person: every reload
  with an open notice counts again. Count people (`uniq(distinct_id)`) for a
  funnel.
- Only a global install whose folder npm can write gets **Update now**; that is
  the only path that can send `update:finished`. An npx launch gets a copy
  button (`copy_command`) and finishes by being started again, which sends no
  update event; count it with the next `app:session_started` on a newer
  `app_version` (query 6.1, `running_newer`).
- `update:clicked` counts every button, `later` and `dismiss` included, so
  "clicked" is not "tried to update": filter `action IN ('update_now',
  'copy_command')`.
- A dismissed version stays hidden in that browser profile for good
  (`cozyclay:update-dismissed`), and the notice waits for the first frame and
  idle time, so a short session can end before the first poll.

## New events

All four are closed-schema events (`src/analytics-strict.js`), so they are
passive and never move `action_count_bucket`. Builds up to 3.3.6 have none:
a missing row is **unknown, not 0**.

| Event | Properties | Fired |
| --- | --- | --- |
| `project:save_failed` | `reason`: `missing_resources` (a referenced file is gone), `too_large` (embedded resources over the limit), `permission` (the browser refused the write), `disk_full`, `deadline` (the command ran out of time before the write), `changed` (the document or scene changed during the save), `file_gone` (the file handle no longer exists), `other` | A project save that ended in an error (`src/domains/scenes.js` `saveProject`). A closed file picker is a cancel and sends nothing. 10 per session |
| `project:autosave` | `result` (`ok`, `failed`), `reason` (`none`, `quota`, `blocked`, `other`) | The scene document written to `localStorage` after every edit (`persistScenes`): the first result in a page load, then each change of result or reason. 10 per session |
| `project:imported` | `kind` (`image`, `mesh`), `outcome` (`ok`, `failed`) | A picture or model file the user brought in from the file picker or by a drop (`asset.import` with a file, `src/domains/objects.js`). Agent and MCP imports, and stored assets placed from the shelf, are not counted. 20 per session |
| `edit:redone` | `result` (`done`, `noop`, `refused`) | A user redo, key or menu (`src/domains/scene-undo.js`). 20 per session |

## Contract corrections in this document

- `export:menu_opened` has no `mode` since the analytics hygiene release; the
  attempt table now says so.
- `export_kind` lists `ai_reference`; `workflow_send` and the `cclayproject`
  format are older rows only, and the allowlist no longer accepts them.
- `guide:*` `mode` also takes `demo` (the first-open tour) and `first_step`.
- `app:gl_recovery` has its row in the GPU-loss contract.
- `motion:run_finished` is the agent's motion tool event; its contract is in
  "Motion tool runs".
- `action_count_bucket`: the passive set is written out under "Definition
  changes".
- `scene_source` is closed in the allowlist, per event (see the `scene:loaded`
  section above); a starter open sends one `scene:loaded` since issue #1415,
  and "Why sample loading is not own-project retention" now says so.

# Analytics and privacy

This is the full disclosure behind the short version on [cozyclay.org/privacy](https://cozyclay.org/privacy/). The queries that consume these events are in [`analytics-queries.md`](analytics-queries.md).

## The hosted site

The home and installation pages can send a page view and button categories via PostHog. The landing setup in `src/site/landing-analytics.js` uses lite mode. It never starts session recording. Cloudflare Web Analytics provides page counts.

The editor at `/app/` and `/scene/` sends the anonymous usage events below through a small client of its own (`src/telemetry-client.js`), with the identifier the site already uses. It loads no analytics SDK, records no screen replay, and honors Do Not Track. External hosts and agents have their own data settings.

## The npm package

The editor's page can only talk to its own local server. It posts each event there, and `bin/telemetry-relay.mjs` checks it against a fixed list and sends it on under the installation's random identifier, which the page never learns. `bin/agent-usage.mjs` counts the scene tools an agent uses over MCP or the command line. `cclay telemetry off`, `COZYCLAY_TELEMETRY=0` and `DO_NOT_TRACK=1` stop all of it, also for a page that is already open. Source checkouts and unsigned copies send nothing. See the [previous disclosure](https://github.com/HaD0Yun/CozyClay/blob/ea8f5ff4/docs/privacy.md) for older releases.

## Shared event reference

The table lists the shared validator's accepted events alongside the launcher's own event. The website uses `$pageview` and `landing:cta_clicked`. The official launcher uses `cli:launched` and `agent:tools_used`. The rest come from the scene editor; some belonged to 3.x and are no longer sent.

| Event | Purpose |
| --- | --- |
| `install:first_launch` | First run of the official npm package |
| `app:session_started` | Start of an official npm package session; `session_id`, the same page-load id `app:session_checkpoint` and `app:session_ended` carry |
| `cli:launched` | Once per npm run, sent by the launcher itself (not the browser) when the editor page is first served, whichever command serves it, so a run whose browser blocks analytics is still counted: the same anonymous installation id, `app_version`, `install_kind`, `launch_host`, `launch_entry` (`studio` for `cozyclay` itself, `serve` for `cclay scene serve`, `mcp` for the MCP server of a coding agent), operating-system label, `internal_qa`, `update_status` (the same cached value the page starts with) and `first_launch` (true until the analytics host has accepted one `cli:launched` saying so, or the page has confirmed `install:first_launch`). Not sent when telemetry is off, from a source checkout or any copy that fails the package signature, or on a GitHub Actions runner |
| `app:session_ended` | The launcher can supply a first-launch source from an explicit --via flag. Each browser session has a random session_id. The summary reports duration_bucket, engaged_bucket (time with a click, key or scroll at least every minute), action_count_bucket and scenes_touched (capped at 20). |
| `app:session_checkpoint` | When the tab becomes hidden, a checkpoint carries session_id, checkpoint_seq (1 to 20), duration_bucket, action_count_bucket, scenes_touched and the friction fields below except active_time. The first checkpoint requires 15 seconds and subsequent changes require a 60-second gap. |
| `app:friction_summary` | Session duration (active_time), counts of refused actions (refusals_ui, refusals_agent), edits, undos, errors, rage_clicks, dead_clicks, empty searches (search_empty) and long_tasks, the longest task (long_task_max) and share of late playback ticks (late_tick_ratio). Counts use the buckets 0, 1, 2, 3, 4-5, 6-10 and gte11. |
| `agent:tools_used` | How coding agents use the scene tools over MCP or the command line, sent by the launcher and not the browser: surface (mcp or cli), client (one of a fixed list such as claude_code, codex or cursor, else other or unknown), the number of calls, calls per tool (tool_read, tool_edit, tool_write, tool_status, tool_capture, tool_control, tool_export), failed calls and their fixed reason (fail_stale, fail_no_match, fail_rejected, fail_offline, fail_busy, fail_syntax, fail_refused, fail_retry, fail_invalid, fail_other), and the editor steps run and those that changed nothing (steps, steps_unchanged). The first call goes out at once, the rest as counts. Never a file, code, an argument, an answer, a prompt or an error message. |
| `craft:first_edit` | The first change you make by hand in a page load: edit_kind (shot_edit, object_insert, object_transform, pose_edit or scene_edit) and definition_version. An agent's change is not counted. |
| `edit:undone` | An undo by key or menu, at most 20 per session: kind (shot, object, pose or other), age of the edit (lt2s, 2-10s, 10-60s or gte60s), via (key or menu) and result (done or noop). Never what was undone. |
| `studio:refused` | An action the editor did not carry out, at most three per action and code in a session: command (the editor's own name for the action, such as shot.frame), code (INVALID_ARGUMENT, NOT_APPLICABLE, SHOT_RANGE_OCCUPIED, TIMELINE_FULL, CAMERA_KEY_STOPS or other), origin (ui or agent) and phase. Never the values given or the message shown. |
| `ui:rage_click`, `ui:dead_click` | Three or more fast clicks on one control, and a click that did nothing, at most two per control in a session: control (a fixed name of the button or the area it stands in), clicks (3, 4-5 or gte6) and changed; reason (aria_disabled or no_effect). Never a position on the screen, a label or text. |
| `scene:source_failed` | Your scene file did not load or stopped while running, at most five each in a session: phase (load or run) and error_type (a built-in name such as TypeError, other or non_error). Never the message, the code or the file name. |
| `help:shortcuts_opened` | Help > Keyboard shortcuts was opened. No properties. At most 3 per session |
| `search:no_results` | A search in the Content browser (`surface` `assets`) or the Outliner (`outliner`) that has shown nothing for 1 second: `surface` and `query_len` (the length of the search, `1`, `2-3`, `4-8` or `gte9` characters). At most 3 per `surface` per session; every one moves `app:friction_summary.search_empty`. Never the search text |
| `feature:used` | One signal per feature per session (`pose_edit` is a real pose change; `export_storyboard` and `export_render_pass` are counted too; `sample_motion` is installing one of the Motion tab's sample takes; `agent_demo` is pressing one of the hosted Agent panel's ready-made requests) |
| `$pageview` | Funnel and drop-off analysis |
| `scene:created` | Funnel and drop-off analysis; carries `scene_source` (`startup`, `new_project` or `ui`: how the scene was made) and, for a new project, `cast_style` (`rig`, `capsule` or `hybrid`) |
| `cast:proxy_added` | A capsule figure was added to the scene; `surface` is `assets`, `agent` or `mcp`. No name or position |
| `export:attempt_started`, `export:attempt_succeeded`, `export:attempt_failed`, `export:attempt_cancelled` | One export attempt; `export_kind` is `video`, `depth_video`, `frame`, `keyframe_pack`, `storyboard` (the shot-grid PNG), `render_pass`, `otio` or `ai_reference`, plus `format` (`mp4`, `png`, `zip` or `otio`), surface, `is_retry`, `retry_of` (the retried attempt's id, only on a retry), `objects` (scene object count bucket: `0`, `1-3`, `4-10`, `gte11`), duration bucket and failure code. Failures and cancellations add `stage` (`preparing`, `encoding`, `finalizing`, `handoff`) and `progress` (`0`, `1-25`, `26-50`, `51-75`, `76-99` percent). Never file names or content |
| `export:saved` | One per saved export file: `method` (`workspace` = written into the export folder you chose, `download` = browser download) and `reason` (`none`; `unsupported` = the browser has no folder access; `no_workspace` = no folder chosen; `permission` = folder access denied; `write_failed` = the folder write failed and the file fell back to a download). Never the file name or path |
| `export:menu_opened` | The Export menu opened, once per open: `surface` (`studio` or `embed`), `webcodecs` (whether this browser has the video encoder an MP4 export needs; a yes/no check, not a codec test) and `shots` (shot count bucket: `0`, `1-3`, `4-10`, `gte11`). Never shot names or what you exported |
| `scene:loaded` | Funnel and drop-off analysis: one per scene a person or the agent opens, with `scene_source` (`local`, `starter` or `launch`: where the open came from). A scene another tab or the Workflow switched to is not sent, the same scene opened again from the same source within 10 seconds is the same open, and at most 20 leave in a minute and 200 in one page load. Never the scene's or the project's name |
| `project:saved` | User-owned project persistence |
| `project:opened` | Return to a saved project (age bucket) |
| `project:save_failed` | A project save that ended in an error (a closed file picker is not counted), at most 10 per session: `reason` (`missing_resources`, `too_large`, `permission`, `disk_full`, `deadline`, `changed`, `file_gone` or `other`). Never the project name, the file name, a path or the error message |
| `project:autosave` | The browser's session copy of the scenes, written after every edit: its first result in a page load and each change after it, at most 10 per session: `result` (`ok` or `failed`) and `reason` (`none`, `quota`, `blocked` or `other`). Never what was saved |
| `project:imported` | A picture or 3D model file brought into the project from the file picker or by dropping it, at most 20 per session: `kind` (`image` or `mesh`) and `outcome` (`ok` or `failed`). Never the file name, its size or its contents |
| `craft:first_action` | Funnel and drop-off analysis |
| `app:error` | Uncaught errors and unhandled rejections: type label, source, the studio UI language (`locale`: en, ko, zh or other), for the app's own bundle only file name + line/column, and `where`: the studio area of the first frame that is the app's own code (viewport, motion, agent, timeline, inspector, export, io, ui, app, core, vendor, other or unmapped), looked up in the browser from a table of area numbers shipped with the build. Never messages, stacks, URLs, or paths |
| `app:render_crash` | A render error caught by the crash screen, at most two per session: `error_type` (the `app:error` label set) and `locale` (the studio UI language: en, ko, zh or other). Never messages, stacks, component or file names |
| `app:gl_lost` | The 3D view lost WebGL, once per kind per session: `kind` (`unavailable` at startup, `context_lost` later). Never the renderer string |
| `app:gl_recovery` | How a lost 3D view ended, at most three per outcome per session: `outcome` (`restored` by the browser, `reloaded` from the notice, `left` with the view still lost) and `wait` (lt1s, 1-4s, 4-15s, gte15s). Never the renderer string |
| `studio:ready` | Once per session: how long the studio took to show its first frame, from page navigation to the first frame after the first render: `boot` (`lt2s`, `2-5s`, `5-15s` or `gte15s`). Never what was loaded |
| `playback:summary` | One per playback run (play until stop, or until the frame rate or speed changes), at most 10 per session: `duration` (`lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m` or `gte5m`); `late_ticks`, an estimate of dropped frames, not a measured one: the share of playback timer ticks that had to catch up more than one frame (`0`, `lt5`, `5-20`, `20-50` or `gte50` %); `max_catchup` (the most frames one tick caught up: `1`, `2`, `3-5` or `gte6`); `fps` (`12`, `24`, `30`, `60` or `other`); `speed` (`0.5`, `1`, `2` or `other`); `measured_fps` (the browser's frame rate during playback, the `device:profile` frame-rate buckets). Every run also feeds `app:friction_summary.late_tick_ratio`. Never the scene, the take or the frame range |
| `update:notice_shown` | The update notice appeared in the top bar of an npm studio, once per session: `kind` (`global` or `npx`) and `behind` (`patch`, `minor` or `major`: how far the running version is behind the newest release). Never a path or a command |
| `update:clicked` | A button on the update notice, at most 10 per session: `action` (`update_now`, `copy_command`, `later`, `dismiss`, `release_notes` or `restart`) and `kind` (`global` or `npx`) |
| `update:finished` | A one-click update ended, at most 3 per session: `outcome` (`ok` or `failed`), `error_class` (`none`, `permission`, `network`, `node_version`, `npm_missing` or `other`) and `duration` (`lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m` or `gte5m`). Never npm's output, a path or the command line |
| `update:restarted` | **Restart now** ended in the tab that pressed it, once per session: `outcome` (`ok`: the updated launcher answered; `timeout`: it did not within 30 seconds). Never a version string, a path or the command line |
| `device:profile` | Once per session: GPU vendor/class, WebGL version, CPU/memory buckets, and a frame-rate bucket. Never the raw renderer string |
| `export:blocking_frame_succeeded` | Funnel and drop-off analysis |
| `sculpt_run` | One per finished Sculpt mode run: `outcome` (`done`, `cancelled`, `failed`), `rounds` (0-10), `final_iou` (match against the reference image, 0-1 to two decimals; omitted when unscored), `duration_ms` and `had_target` (reworked an existing sculpt). Never the reference image, recipe, part names or sculpt id |
| `activation:completed` | Funnel and drop-off analysis |
| `landing:cta_clicked` | The type of link or button pressed, without copied text or URL |
| `export:video_succeeded` | Successful video export format |
| `export:keyframe_pack` | Entry count and source of a legacy workflow pack |
| `playground:opened`, `playground:first_action` | Legacy playground opens and first actions |

## The npm package

A signed launcher can send a single launch event when its editor page is first served. It keeps a random
installation identifier in `~/.config/cozyclay/state.json` so returning use can
be counted across normal CLI restarts, ports and browser storage resets
(`$XDG_CONFIG_HOME/cozyclay/state.json` when configured). Different state files get independent
random IDs, with no fingerprinting, account linking or cross-device matching.
Do not copy this state file between users. Source checkouts, forks,
development servers, CI, and tests do not send analytics. Official npm
artifacts carry a signature checked by the launcher, so copying or repackaging
the source does not enable telemetry. (Releases 3.2.1 to 3.3.6 skipped that check,
so a source checkout started with `node bin/cozyclay.mjs` after a build sent
page events marked `install_kind: "clone"`; 3.3.7 restores it,
and `cclay telemetry status` says `off (source checkout)` there.)

The event carries `distribution`, `origin_kind`, `app_version`, the operating system, `internal_qa`, `first_launch`, `install_kind`, `launch_host`, `launch_entry` and `update_status`. An MCP server whose editor is never opened sends nothing. The event contains no prompt text, file names, paths, project content or user-entered text. The launcher's update check is separate. It can contact the npm registry and fetch public release notes from `api.github.com` when a newer version is available.

## The Desktop app

CozyClay Desktop has its own disclosure on [cozyclay.org/privacy](https://cozyclay.org/privacy/#desktop). Unlike the
events above, its Early Access diagnostics are linked to the signed-in account, and the account keeps the two-letter
country code Cloudflare reads when they arrive (never the IP address with it). Both are kept for 90 days and stop when
Early Access diagnostics is turned off in Settings, General, Privacy.

## Controls

```bash
cclay telemetry status
cclay telemetry off
cclay telemetry on
```

`COZYCLAY_TELEMETRY=0` and `DO_NOT_TRACK=1` disable collection for a launch.
The site respects Do-Not-Track. Disabling launch telemetry with
`cclay telemetry off` deletes the stored ID. Enabling it later creates an
unlinked new ID (nothing derived from the old one is kept). The first-launch
receipts are retained, and an opt-out while an ID existed writes them if they
were missing, so re-enabling does not manufacture another new-install event. Environment overrides only
suspend collection and do not erase the stored ID.

## Explicit internal / QA traffic

Internal marking is opt-in and independent of telemetry consent:

```bash
cclay telemetry internal on
cclay telemetry internal off
```

The CLI stores the boolean `internalQa` in the same state file and applies it
on the next launch. The installation page accepts `/studio/?internal_qa=1` to mark this browser
or `?internal_qa=0` to clear the marker. A single explicit value persists in
`cozyclay.internalQa` in localStorage. The CLI uses its own setting.

See [the external cohort queries and baseline procedure](analytics-queries.md#population-identity-and-time-contract)
for complete KST weeks, distinct-ID denominators, retention maturity and
coverage limits.

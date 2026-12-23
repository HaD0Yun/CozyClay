# Analytics and privacy

This is the full disclosure behind the short version on [cozyclay.org/privacy](https://cozyclay.org/privacy/). The queries that consume these events are in [`analytics-queries.md`](analytics-queries.md).

## The hosted site

[cozyclay.org](https://cozyclay.org/) collects anonymous usage analytics via [PostHog](https://posthog.com/) (US Cloud). There are no cookies. The hosted studio (`/app/`) records an anonymous [session replay](https://posthog.com/docs/session-replay) of what is on screen, with the 3D viewport sampled at 2 frames per second; all input text and the agent transcript (`.agent-transcript`) are masked, and console logs, network headers and bodies are not recorded. The landing page and the npm package never record replays (`src/analytics-values.js`). A random pseudonymous identifier is kept in your browser's localStorage so that returning visits and retention can be counted; it is never linked to an account or project content and is removed by clearing site data or opting out.

## Events collected

| Event | Purpose |
| --- | --- |
| `install:first_launch` | First run of the official npm package |
| `app:session_started` | Start of an official npm package session; `session_id`, the same page-load id `app:session_checkpoint` and `app:session_ended` carry |
| `cli:launched` | Once per npm run, sent by the launcher itself (not the browser) when the studio page is first served, so a run whose browser blocks analytics is still counted: the same anonymous installation id, `app_version`, `install_kind`, `launch_host`, operating-system label, `internal_qa`, `update_status` (the same cached value the page starts with) and `first_launch` (true until the analytics host has accepted one `cli:launched` saying so, or the page has confirmed `install:first_launch`). Not sent when telemetry is off, from a source checkout or any copy that fails the package signature, or on a GitHub Actions runner |
| `app:session_ended` | Session duration, action count and per-group edit gesture counts (`pose`, `camera`, `object`, `shot`, `prompt`), all bucketed; `scenes_touched`, the number of scenes created or loaded, as an exact count capped at 20 (not bucketed); `session_id`, an opaque random id made once per page load, so each page load sends one `app:session_ended` |
| `app:session_checkpoint` | The same summary `app:session_ended` and `app:friction_summary` carry, sent when the Studio tab is hidden, so a session that ends in a crash, a killed process, a sleeping computer or a discarded tab still reports its length up to the last time its tab was hidden: `session_id` (the page load's id), `checkpoint_seq` (its number in the page load, 1 to 20), `duration_bucket`, `action_count_bucket`, `scenes_touched`, the five edit gesture buckets and the friction counters, all with the values listed for those two events (`active_time` is left out: it equals `duration_bucket`). Not in the first 15 seconds of a page load, not within 60 seconds of the last one, not when nothing changed since the last one, at most 20 per page load and none after the session ended. Never what was edited |
| `app:friction_summary` | Once per session, next to `app:session_ended`: how much friction the session had, as closed buckets only. `active_time` (the session duration bucket); counts of refusals the Studio gave the user (`refusals_ui`) and the agent (`refusals_agent`), user undos (`undos`), errors (`errors`), browser long tasks (`long_tasks`) and motion compiles (`compiles`), each as `0`, `1`, `2`, `3`, `4-5`, `6-10` or `gte11`; the longest long task (`long_task_max`: `lt50`, `50-150`, `150-500`, `500-2000`, `gte2000` ms); the share of late playback ticks (`late_tick_ratio`: `0`, `lt5`, `5-20`, `20-50`, `gte50` %). `rage_clicks` and `dead_clicks` count every `ui:rage_click` and `ui:dead_click`, `shortcut_ignored` every `shortcut:ignored`, `search_empty` every `search:no_results`, and `nav_thrash` and `camera_thrash` every `nav:thrash` and `camera:thrash`, including those past their event's cap. Never which command, control, key or text was involved |
| `studio:refused` | A command the Studio refused, as closed values only: `code` (one of the Studio's fixed error codes, such as `INVALID_ARGUMENT`, `STALE_SCENE` or `TARGET_BUSY`, else `other`), `origin` (`ui` for the user's own control, `agent` for the agent or an MCP client), `phase` (`admission`, refused before any change, or `commit`, refused after it started changing) `group` (the command's family: `object`, `shot`, `cast`, `scene`, `motion`, `edit`, `task`, `agent` or `other`) and `command` (the refused action's id, such as `object.set` or `shot.frame`, only when it is one of the actions or controls the Studio itself declares; a name the caller made up is left out). For `INVALID_ARGUMENT` also `rule` (which kind of check failed: `type`, `unknown_field`, `missing`, `items`, `unique`, `format`, `enum`, `range`, `variant`, `unknown_action`, `spec`, `recipe`, `check` or `unclassified`) and, when known, `field` (the path of the field that failed, as the command's own schema names it, with list positions folded: `$.args.framing.intent.size`, `$.args.ops[].position`; a field name the caller made up is cut off). At most 3 per `code`, `command` (or `group`, without one), `field` (or `rule`) and `origin` per session; the rest are only counted in `app:friction_summary`. A cancel the caller asked for is not a refusal. Never the command's arguments, target or message |
| `edit:undone` | A user undo (agent undos are not counted): `age` (`lt2s`, `2-10s`, `10-60s` or `gte60s` since the undone edit was made, only when the undo was done and its age is known), `kind` (`pose`, `camera`, `object`, `shot`, `prompt`, `agent_turn` for the agent's whole turn, `ik_preview` for an un-applied IK drag, or `other`), `via` (`key`, `menu` or `button`) and `result` (`done`, `noop` when there was nothing to undo, or `refused`). At most 20 per session. Never what was undone |
| `agent:turn_summary` | One per agent turn: `turn_id` (the same random id as `agent:turn_*`); `outcome` (`succeeded`, `failed` or `cancelled`); `wall` (the turn's length) and `first_tool` (time to the first tool call, absent without tools), each `lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m` or `gte5m`; counts of tool calls (`tool_calls`), failed tool calls (`tool_failed`), tool calls the Studio refused (`refused`), commands re-sent once after a stale revision or a busy gesture (`stale_retry`) and motion compiles (`drafts`), each as `0`, `1`, `2`, `3`, `4-5`, `6-10` or `gte11`; `refusal_top` (the most frequent refusal code, or `none`); `authored` (true or false: the turn changed the scene); `qa_first` and `qa_last` (`clean` or `problems`, absent without drafts); `qa_trend` (`improved`, `flat`, `worse`, or `na` with fewer than 2 drafts); `stuck` (true or false: the motion compiler's stop rule fired); `cancel_phase` (`before_tool`, `during_tool`, `after_tool` or `na`). No prompt text, tool names, messages or responses |
| `agent:turn_succeeded`, `agent:turn_failed`, `agent:turn_cancelled` | One per agent turn, when it ends: `turn_id`, `duration_bucket` and, for a failure or a cancel, `failure_code`; a success also `authored`, `refused_bucket` and, from 3.3.7, `tool_failed` (failed tool calls: `0`, `1`, `2`, `3`, `4-5`, `6-10` or `gte11`). From 3.3.7 a turn end the local agent reports also carries `engine` (`lowvis` or `old`), `tokens_in`, `tokens_out` and `tokens_cache_read` (`0`, `lt1k`, `1k-10k`, `10k-100k`, `100k-1m` or `gte1m`), `cost_cents` (the model cost the agent computed, in US cents: `0`, `lt1`, `1-10`, `10-100`, `100-500` or `gte500`), `provider` (as for `agent:prompt_sent`, or `other`), `model_family` (`claude_opus`, `claude_sonnet`, `claude_haiku`, `claude_fable`, `claude_other`, `gpt`, `gemini`, `minimax`, `kimi`, `scripted` or `other`; never the model's name) and, for a coordinator turn in task mode, `tasks_dispatched`, `tasks_ok`, `tasks_failed` and `tasks_stopped` (tasks queued or ended since the previous such turn, bucketed as `tool_failed`). Never the prompt, the reply or a message |
| `agent:post_turn_edit` | One per agent turn: `turn_id` (the same random id) and the user's own edit gestures in the 120 seconds after the turn ended, closed early when the next turn starts or the page closes. `edited` (true or false); counts per group (`pose`, `camera`, `object`, `shot`, and `prompt_block`, which counts edits to a take's prompt and take fields), each as `0`, `1`, `2`, `3`, `4-5`, `6-10` or `gte11`, where one continuous drag is one gesture; `first_delay` (time to the first edit: `lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m` or `gte5m`), only when `edited` is true. Never which object or what changed |
| `motion:draft_compiled` | One per motion compile (each draft the agent's motion work produces), at most 50 per session; the rest only move `app:friction_summary.compiles`. `draft_index` (the draft's number for its character in the turn) and `qa_problems` as `0`, `1`, `2`, `3`, `4-5`, `6-10` or `gte11`; `qa_clean`; `qa_frames` (frame-level QA issues: `0`, `1-10`, `11-50`, `51-200` or `gte201`); `compile` (the whole compile, QA included: `lt50`, `50-150`, `150-500`, `500-2000` or `gte2000` ms); `installed`, `stuck`, `repaired`, `searched` and `adjusted` (true or false); `frames` (take length: `lt30`, `30-120`, `121-480` or `gte481`). Never the motion spec, the take, skill names or QA text |
| `motion:run_finished` | One per run of the agent's motion tool, when it ends, sent by the tool, not the motion engine: `turn_id` (the agent turn it ran in, or for a task agent's run and a run that ended after its turn, the conversation's turn that carried it), `outcome` (`ok`, `refused`, `failed` or `cancelled`), `reason` when not ok (`kept`: the motion was not installed; `scene`: another scene was open; `studio`: the Studio refused the install; `upstream`: the model or the proxy failed; `aborted`: stopped; `other`), `duration` (`lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m` or `gte5m`), `frames` (clip length: `lt30`, `30-120`, `121-480` or `gte481`) and `characters` (how many it animated: `0`, `1`, `2`, `3`, `4-5`, `6-10` or `gte11`); from 3.3.7, for a run whose writer answered, `compiles`, `model_calls` (the writer's model calls) and `rows_left` (the engine's rows its last compile left), each `0`, `1`, `2`, `3`, `4-5`, `6-10` or `gte11`, `missing_reported` (true or false: its report named something missing, never what) and `edit` (true or false: it changed a kept motion rather than writing a new one); and `ran_in` (`turn`, `task` for a task agent's run, `after_turn` for a run that ended after its turn). Never the request, the motion spec, the clip or the writer's report. Queries: [Motion tool runs](analytics-queries.md#motion-tool-runs-motionrun_finished) |
| `agent:tool_executed` | One per tool call of the agent: `turn_id`, `tool_category`, `tool_name` (the agent's own tool, from a closed list of its tool names in `src/analytics-values.js` `AGENT_TOOL_NAMES`; any other name is sent as `other`), `outcome` and `duration_bucket`. Never arguments or results. Queries: [Agent tools by name](analytics-queries.md#agent-tools-by-name-30-days) |
| `shortcut:ignored` | A bound Studio key that did nothing, as closed values only: `key_class` (`undo`, `redo`, `mode`, `transform`, `frame`, `duplicate` or `delete`) and `reason` (`no_selection`, `wrong_mode`, `workflow_mode`, `busy` or `empty_history`). At most 5 per `key_class` per session; the rest only move `app:friction_summary.shortcut_ignored`. Keys typed into a text field, a list box or an editable area, and keys of an input-method composition, are never looked at. Never the key character |
| `shortcut:unbound` | A common key combination the Studio has no binding for, pressed outside any text field: `combo` (`copy`, `paste`, `cut`, `select_all`, `group`, `find`, `rename` or `help`). At most 3 per `combo` per session. Never the key character |
| `help:shortcuts_opened` | Help > Keyboard shortcuts was opened. No properties. At most 3 per session |
| `search:no_results` | A search in the Content browser (`surface` `assets`) or the Outliner (`outliner`) that has shown nothing for 1 second: `surface` and `query_len` (the length of the search, `1`, `2-3`, `4-8` or `gte9` characters). At most 3 per `surface` per session; every one moves `app:friction_summary.search_empty`. Never the search text |
| `nav:thrash` | 4 or more switches of one panel or mode within 10 seconds with no edit in between: `surface` (`dock_tab`, `mode` or `agent_panel`), `switches` (`4-5`, `6-10` or `gte11`) and `window_s` (always `10`). At most one per `surface` every 30 seconds; every one moves `app:friction_summary.nav_thrash`. Never which tab or mode |
| `camera:thrash` | 6 or more viewport camera moves (orbit, fly or pan drags) within 20 seconds with no edit in between: `gestures` (`6-10` or `gte11`), `kind_mix` (`orbit`, `fly`, `pan` or `mixed`) and `window_s` (always `20`). At most one every 30 seconds; every one moves `app:friction_summary.camera_thrash`. Never a camera position or view |
| `agent:connect_opened` | The model-connect list opened: `entry` (`first_run`, `failure_card`, `signed_out`, `menu` or `other`; the signed-out card reads `first_run` until this browser profile has connected once). At most 5 per session |
| `agent:connect_started` | One model-connect attempt began: `provider` (one of the providers CozyClay configures — `openai-codex`, `anthropic`, `anthropic-subscription`, `openai`, `google`, `google-antigravity`, `minimax`, `minimax-cn`, `openrouter`, `cliproxy`, `openai-compatible` — or `other`) and `method` (`oauth`, `api_key` or `chatgpt`) |
| `agent:connect_finished` | That attempt ended: `provider`, `method`, `outcome` (`ok`, `failed`, `cancelled` with the Cancel button, `abandoned` when closed or left unfinished), `step` it had reached (`list`, `prompt`, `waiting` or `done`) and `duration` (`lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m` or `gte5m`); for an attempt that did not connect, `reason` when known (`timeout`, `callback_error`, `port_busy`, `user_closed` or `other`). Never the key, token, account, email or error text |
| `agent:model_changed` | A model picked in the agent's model list: its `provider` (as above, or `other`) and `after_failure` (whether the last agent turn had failed). At most 10 per session |
| `agent:connect_tested` | A connection test ran right after a key, server address or model was added or changed, or when Test connection was pressed: `provider` (as for `agent:connect_started`, or `other`) and `result` (`ok`, `key_rejected`, `unreachable`, `model_not_found`, `rate_limited`, `timeout` or `other`). At most 20 per session. Never the key, the server address, the model name or the provider's error text |
| `agent:prompt_sent` | One per prompt sent to the agent: `turn_id` (the same random id as `agent:turn_*`); `provider` (as for `agent:connect_started`, or `other`); `via` (`typed`, `retry_button`, `regenerate`, `chip` or `supervisor`); `prompt_len` (`1-20`, `21-80`, `81-240` or `gte241` characters); `compose_ms` (first keystroke to send, typed prompts only) and `gap` (since the previous turn ended, or `first`) as `lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m` or `gte5m`; `similarity` (`first`, `same`, `near` or `different`, computed in the browser against the previous prompt's words); `prev_outcome` (`succeeded`, `failed`, `cancelled` or `none`); `turn_index` (`1`, `2`, `3`, `4-5`, `6-10` or `gte11`); `attached` and `task_mode` (true or false); for the openai-compatible provider only, `endpoint`: the class of its server address (`local` for this machine, `lan` for a private network, `hosted` or `unknown`), never the address. Never the prompt text or its words |
| `ui:rage_click` | Three or more fast clicks (within 1 second and 24 pixels) on one primary control: `control` (a control id from a fixed list, such as `tl_play` or `export_video`, or `other`), `clicks` (`3`, `4-5` or `gte6`) and `changed` (whether the Studio responded within half a second). At most 2 per control per session. No coordinates, no text, no element or object ids |
| `ui:dead_click` | A click on a primary control that did nothing: `control` (as above) and `reason` (`aria_disabled` when the control was disabled, `refused` when the Studio refused the command, `no_effect` when nothing changed within half a second). At most 2 per control per session. Clicks into text fields are never observed |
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
| `edit:redone` | A user redo (key or menu), at most 20 per session: `result` (`done`, `noop` when there was nothing to redo, or `refused`). Never what was redone |
| `craft:first_action` | Funnel and drop-off analysis |
| `craft:first_edit` | First meaningful Studio edit (`edit_kind`, `definition_version: 2`) |
| `playground:first_edit` | First meaningful Playground edit, separate from the Studio funnel |
| `app:error` | Uncaught errors and unhandled rejections: type label, source, the studio UI language (`locale`: en, ko, zh or other), for the app's own bundle only file name + line/column, and `where`: the studio area of the first frame that is the app's own code (viewport, motion, agent, timeline, inspector, export, io, ui, app, core, vendor, other or unmapped), looked up in the browser from a table of area numbers shipped with the build. Never messages, stacks, URLs, or paths |
| `app:render_crash` | A render error caught by the crash screen, at most two per session: `error_type` (the `app:error` label set) and `locale` (the studio UI language: en, ko, zh or other). Never messages, stacks, component or file names |
| `app:gl_lost` | The 3D view lost WebGL, once per kind per session: `kind` (`unavailable` at startup, `context_lost` later). Never the renderer string |
| `app:gl_recovery` | How a lost 3D view ended, at most three per outcome per session: `outcome` (`restored` by the browser, `reloaded` from the notice, `left` with the view still lost) and `wait` (lt1s, 1-4s, 4-15s, gte15s). Never the renderer string |
| `studio:ready` | Once per session: how long the studio took to show its first frame, from page navigation to the first frame after the first render: `boot` (`lt2s`, `2-5s`, `5-15s` or `gte15s`). Never what was loaded |
| `playback:summary` | One per playback run (play until stop, or until the frame rate or speed changes), at most 10 per session: `duration` (`lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m` or `gte5m`); `late_ticks`, an estimate of dropped frames, not a measured one: the share of playback timer ticks that had to catch up more than one frame (`0`, `lt5`, `5-20`, `20-50` or `gte50` %); `max_catchup` (the most frames one tick caught up: `1`, `2`, `3-5` or `gte6`); `fps` (`12`, `24`, `30`, `60` or `other`); `speed` (`0.5`, `1`, `2` or `other`); `measured_fps` (the browser's frame rate during playback, the `device:profile` frame-rate buckets). Every run also feeds `app:friction_summary.late_tick_ratio`. Never the scene, the take or the frame range |
| `guide:opened` | The first-60-seconds guide, the camera tutorial, the first-open tour or the first-step card opened, at most once per session: `mode` (`animation`, `camera` for the camera tutorial, `demo` for the first-open tour, or `first_step` for the first-step card). Never step text or what you did |
| `guide:step` | A guide step marked done, each step at most once per session: `mode` (`animation`, `camera` for the camera tutorial, `demo` for the first-open tour, or `first_step`), `step` (`1` to `8`; for `first_step` the action that closed the card: `1` orbit, `2` pose, `3` agent) and `step_ms` (time on that step: `lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m` or `gte5m`) |
| `guide:dismissed` | The guide closed before its last step, at most once per session: `mode` (`animation`, `camera` for the camera tutorial, `demo` for the first-open tour, or `first_step`) and `reached` (`1` to `8`, the step it was showing) |
| `guide:completed` | The guide's last step marked done, at most once per session: `mode` (`animation`, `camera` for the camera tutorial, `demo` for the first-open tour, or `first_step`) |
| `agent:panel_toggled` | The agent panel opened or closed, at most 10 per session: `open` (true or false) and `via` (`key` for Cmd/Ctrl+B, `button` for the toolbar control). Never what the panel showed |
| `object:deleted_soon` | You deleted an object you added in this session, at most 10 per session: `age` (how long after adding it: `lt2s`, `2-10s`, `10-60s` or `gte60s`). Object ids are reused names, so this is an estimate. Never the object's id, name or kind |
| `object:delete_undone` | You undid an object deletion within its 7-second undo window, at most 10 per session: `age` (time from the deletion to the undo: `lt2s` or `2-10s`). Never the object's id, name or kind |
| `update:notice_shown` | The update notice appeared in the top bar of an npm studio, once per session: `kind` (`global` or `npx`) and `behind` (`patch`, `minor` or `major`: how far the running version is behind the newest release). Never a path or a command |
| `update:clicked` | A button on the update notice, at most 10 per session: `action` (`update_now`, `copy_command`, `later`, `dismiss`, `release_notes` or `restart`) and `kind` (`global` or `npx`) |
| `update:finished` | A one-click update ended, at most 3 per session: `outcome` (`ok` or `failed`), `error_class` (`none`, `permission`, `network`, `node_version`, `npm_missing` or `other`) and `duration` (`lt10s`, `10-30s`, `30-60s`, `1-2m`, `2-5m` or `gte5m`). Never npm's output, a path or the command line |
| `update:restarted` | **Restart now** ended in the tab that pressed it, once per session: `outcome` (`ok`: the updated launcher answered; `timeout`: it did not within 30 seconds). Never a version string, a path or the command line |
| `device:profile` | Once per session: GPU vendor/class, WebGL version, CPU/memory buckets, and a frame-rate bucket. Never the raw renderer string |
| `survey:use_case` | Optional one-time question after a successful export: `use_case` and `team`, closed choices only |
| `export:blocking_frame_succeeded` | Funnel and drop-off analysis |
| `sculpt_run` | One per finished Sculpt mode run: `outcome` (`done`, `cancelled`, `failed`), `rounds` (0-10), `final_iou` (match against the reference image, 0-1 to two decimals; omitted when unscored), `duration_ms` and `had_target` (reworked an existing sculpt). Never the reference image, recipe, part names or sculpt id |
| `activation:completed` | Funnel and drop-off analysis |

The app sends only the events in this table: `track()` drops any event name outside its allowlist instead of sending it with empty properties. Geo data comes from ingest-time GeoIP country lookup only — no precise location is collected. Prompt text, asset names, file names, project content, local paths, and any user-entered text are never collected. For a prompt sent to the agent, only two values derived from its text leave the device: a length bucket and a similarity grade (first, same, near or different) that the browser computes against the previous prompt. Neither the text nor its words are sent; the previous prompt is kept in the page only as its set of words, until the page closes.

The 2.x motion-generation events (`motion:generate_requested`,
`motion:preflight_*`, `motion:job_*`, `motion:result_applied`) and
`sample:played` are no longer collected: they left the allowlist on
October 25, 2026.

## The npm package

The official npm package also measures anonymous first launches, sessions, and
the same in-app funnel on its `127.0.0.1` studio. It stores one random
installation identifier in `~/.config/cozyclay/state.json` so returning use can
be counted across normal CLI restarts, ports and browser storage resets
(`$XDG_CONFIG_HOME/cozyclay/state.json` when configured). The browser SDK uses
memory-only storage bootstrapped from that identifier; it does not generate a
new install identity on each launch. Different state files get independent
random IDs, with no fingerprinting, account linking or cross-device matching.
Do not copy this state file between users. Source checkouts, forks,
development servers, CI, and tests do not send analytics. Official npm
artifacts carry a signature checked by the launcher, so copying or repackaging
the source does not enable telemetry. (Releases 3.2.1 to 3.3.6 skipped that check,
so a source checkout started with `node bin/cozyclay.mjs` after a build sent
page events marked `install_kind: "clone"`; 3.3.7 restores it,
and `cclay telemetry status` says `off (source checkout)` there.)

Every regular event and the session-end beacon use the same `distribution`
(`npm` or `hosted`), `app_version` (when available),
`origin_kind` (`local` or `hosted`), a coarse
operating-system label, and (for npm sessions) `install_kind` (`npx`,
`global` or `clone`), `launch_host` (what started this launch, read on every launch:
`desktop` when `COZYCLAY_DESKTOP=1`, the desktop app; `installer` for
`--via installer`, the macOS and Windows installers; `store` for `--via store`,
the store package; else `none`) and `update_status` (`latest`, `outdated`, or `unknown`: the
launcher's cached update check when the page is served, else the launcher's own
answer once its registry check has landed, and after a later check in the same
page load that check's answer; `unknown` when update checks are off
or the registry never answered). The session-end beacons also carry the analytics
session id and the flag that keeps them from making a person profile, as every
other event does. Source checkouts are classified as `clone` and remain telemetry-off.
The update notice asks the launcher on `127.0.0.1` whether a newer release
exists. The launcher answers from that same cached check. Only when a newer
release exists, the launcher also reads that release's public notes from
`api.github.com` once per version (no cookies, nothing about you or your
project in the request; cached in `update-summary.json`) to show its first
sentence in the notice; turning update checks off stops it too. **Update now**
runs `npm install -g cozyclay@<version>` on your machine, and only when you
press it.
`heard_from` on `install:first_launch` comes only from the `--via` launch flag
(`x`, `hn`, `reddit`, `github`, `friend`, `other`, `site`, `playground` or
`installer`); there is no first-launch question. A copied `npx cozyclay --via site`
(or `--via playground`) command supplies that label, and installer starts use
`--via installer`. The label is stored with the first-launch receipt, which the
launcher writes only after the studio page confirms it sent `install:first_launch`.
Session duration and action counts are buckets, and project
events never include names, paths, prompts, or timestamps.

## The Desktop app

CozyClay Desktop has its own disclosure on [cozyclay.org/privacy](https://cozyclay.org/privacy/#desktop). Unlike the
events above, its Early Access diagnostics are linked to the signed-in account, and the account keeps the two-letter
country code Cloudflare reads when they arrive (never the IP address with it). Both are kept for 90 days and stop when
Early Access diagnostics is turned off in Settings, General, Privacy.

## Controls

The npm package prints this disclosure once on first launch. Control it at any
time:

```bash
cclay telemetry status
cclay telemetry off
cclay telemetry on
```

`COZYCLAY_TELEMETRY=0` and `DO_NOT_TRACK=1` disable collection for a launch.
`cclay telemetry off` (above) and `COZYCLAY_TELEMETRY=0` are the opt-out;
either removes or suspends the anonymous installation identifier. Hosted-site visitors can opt out with a content blocker.
Disabling npm telemetry deletes the stored ID; enabling it later creates an
unlinked new ID (nothing derived from the old one is kept). The first-launch
receipts are retained, and an opt-out while an ID existed writes them if they
were missing, so re-enabling does not manufacture another new-install event. Environment overrides only
suspend collection and do not erase the stored ID. Neither opt-out path sends
a session-end beacon after collection has been disabled.

PostHog's free plan retains events for 1 year.

## Explicit internal / QA traffic

Internal marking is opt-in and independent of telemetry consent:

```bash
cclay telemetry internal on
cclay telemetry internal off
```

The CLI stores the boolean `internalQa` in the same state file and applies it
on the next launch/reload. On the hosted Studio or Playground, open
`https://cozyclay.org/app/?internal_qa=1` to mark that browser, or use
`?internal_qa=0` to clear the marker. Only an explicit single `1` or `0` is
accepted; the choice persists in `cozyclay.internalQa` localStorage for that
origin. The URL parameter is read by the app, not by a second landing snippet.
The npm app ignores this parameter and uses the CLI choice.

All app captures, including `$pageview` and the end beacon, carry boolean
`internal_qa` (`false` by default). Queries exclude only explicitly marked
events. Localhost, ports, country and source checkout do not identify internal
people; unmarked official local-app traffic stays in the external cohort.
Marking never enables collection on a disabled build, unapproved origin,
Do-Not-Track or opted-out session. Existing open tabs must
be reloaded after CLI changes. Historical unmarked QA cannot be inferred or
retroactively removed.

See [the external cohort queries and baseline procedure](analytics-queries.md#population-identity-and-time-contract)
for complete KST weeks, distinct-ID denominators, retention maturity and
coverage limits.

## First-edit definition (version 2)

`craft:first_edit` and `playground:first_edit` carry only `edit_kind` and the
numeric `definition_version: 2`. The closed edit-kind set is `pose_edit`,
`object_insert`, `cutout_insert`, `object_transform`, `shot_add`, `shot_edit`,
`camera_key_record`, `rail_edit`, `prompt_block_add`, and `prompt_block_edit`.
An event requires a successful authoring change the user made: a command from
the Studio's own controls that changed the scene, as the command bus records
it. Edits by the agent or an MCP client do not count. Version 1 (earlier
builds) diffed editor state and also counted programmatic edits. Prompt text
and scene values are never event properties.

Deduplication is **per editor session (one App mount), not per install**.
Repeated pointer callbacks, React effects, later edits, undo, and redo cannot
emit another first edit in that mount. A reload or a fresh editor mount starts
a new boundary. Studio and Playground use separate event names and never
contribute to each other's first-edit funnel.

Camera navigation (including look-through fly, orbit, and wheel dolly),
playback/scrubbing, passive scene or project loading, initialization,
restoration, failed/no-op commands, and undo/redo do not qualify. Explicitly recording a camera key or authoring a shot or rail
does qualify; moving a viewing camera alone does not.

The legacy `craft:first_action` / `playground:first_action` streams retain
their existing insertion/camera-key triggers and deduplication unchanged
during migration. Their historical first-launch conversion is not the
percentage of people who edited or used the app. Do not combine those
events with version 1 first-edit events in a conversion numerator.

See [the version-filtered ordered funnel query](analytics-queries.md#first-launch---first-edit---exported-frame)
for a new-install cohort with explicit event ordering and a conversion window.

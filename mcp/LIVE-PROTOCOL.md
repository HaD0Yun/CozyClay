# Scene revisions and the local preview

`cclay live` and the former HTTP tool hub were removed. Connect through [the stdio server](README.md) or save the trusted scene module directly.

The editor and the CLI use the same file and port. The browser loads `/scene/` and requests `/scene/content.js` for a specific revision. A concurrent change returns a conflict so the browser cannot attach the wrong contents to an old revision. File updates reach the editor through `/scene/events`. A connected tab answers state and capture requests through `/scene/query` and `/scene/reply`. These routes are internal to the preview. Source changes are local filesystem operations.

## Recovery

| Result | Next step |
| --- | --- |
| A stale revision, ambiguous replacement or syntax error | Leave the user's file intact. Read it again before proposing a new edit. |
| `serving: false` | Start the preview with the selected file and port. |
| `connected: false` | Open the returned URL. Offline edits can still have been saved. |
| The active preview rejects the exact revision just written | The tool attempts to restore the prior file only while the failed revision is still current. Check the response and re-read. |
| `preview.captureError` | Check the revision and retry the capture separately. |
| A newer revision arrives during an edit | Keep the newest file and inspect the current state. |

The host can restrict the preview with `COZYCLAY_HOST_SECRET_FILE`. A client starting its own preview with `mcp --serve` can query that listener. Credentials are never part of scene contents, MCP results or preview URLs.

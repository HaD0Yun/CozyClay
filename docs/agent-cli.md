# Editing one scene from the terminal

Follow the [setup guide](../INSTALL_FOR_AGENTS.md) to start an editor in the scene directory. Use `cclay scene --help` for the current commands. The editor watches a single trusted JavaScript module, normally `scene/content.js`.

| Task | Command |
| --- | --- |
| Create a new module without replacing an existing file | `cclay scene init` |
| Start a preview and print its local URL | `cclay scene serve` |
| Read the file and its revision | `cclay scene read` |
| Locate part of the current starter | `cclay scene read --find Cube --context 2` |
| Read the active shot and object list | `cclay scene status` |
| Inspect the starter cube | `cclay scene status --inspect Cube --frames 0,24` |
| Capture a sheet of frames | `cclay scene capture --frames 0,24 --out review.jpg` |
| Serve the MCP tools with their own editor | `cclay mcp` |
| Print absolute paths for a client-owned server | `cclay scene config --serve` |

Use `--file PATH` to select a different module. Keep the same file and port for the entire session. Supply `--revision` from the last read or successful edit when writing. The `edit` command accepts a JSON object on standard input containing `find` and `replace`, or `edits` with an array of pairs. The `write` command reads the full JavaScript module on standard input.

The [MCP tools](../mcp/README.md) offer the same operations. The old live hub and its command vocabulary belong to the [previous architecture](https://github.com/HaD0Yun/CozyClay/blob/ea8f5ff4/docs/agent-cli.md).

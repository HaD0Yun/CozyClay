export const HELP = `cozyclay - browser-based 3D staging studio

  npx cozyclay              open scene/content.js of this folder, or the example
  cclay --file PATH         watch a trusted Three.js scene (default port 5196)
  cclay scene init          create scene/content.js without overwriting it
  cclay scene --help        read, edit, inspect and capture a scene
  cclay mcp --file PATH     MCP stdio tools for an agent, with the editor for that file
  cclay update              install the latest cozyclay globally (npm install -g)
  cclay update --check      only compare: exit 0 latest, 10 newer exists, 11 unknown
  cclay update --off|--on   stop or resume update notices
  npx cozyclay --port 5200  serve on another port
  npx cozyclay --no-open    do not open a browser
  npx cozyclay --no-star    never ask about starring the repo
  npx cozyclay --no-update-check
                            do not look for a newer release
  npx cozyclay --via site   say where you found CozyClay (site, playground, x,
                            hn, reddit, github, friend or other); recorded once,
                            with the anonymous first launch
  cclay telemetry status   show anonymous telemetry status
  cclay telemetry off      disable anonymous telemetry
  cclay telemetry on       enable anonymous telemetry
  cclay telemetry internal on|off
                            mark or unmark this installation as internal QA

cclay is the same command, shorter: a global install gives you both.

Only open files from trusted sources. Scene code runs in the browser.`;

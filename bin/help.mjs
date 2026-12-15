export const HELP = `cozyclay - browser-based 3D staging studio

  npx cozyclay              start the studio and open it
  npx cozyclay mcp          run the MCP server (for Claude, Cursor, any MCP client)
  cclay scene --help        edit a standalone Three.js scene over CLI or MCP
  cclay live status         drive a running studio from the terminal
                            (cclay live --help lists every verb)
  cclay update              install the latest cozyclay globally (npm install -g)
  cclay update --check      only compare: exit 0 latest, 10 newer exists, 11 unknown
  cclay update --off|--on   stop or resume update notices (launch line, Studio chip)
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

Everything - staging, posing, compiled motion, cameras, timeline, playback -
runs locally with no extra setup.`;

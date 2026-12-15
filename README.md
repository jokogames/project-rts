# Red Skirmish

A tiny real-time strategy game built with [Bevy](https://bevyengine.org) 0.20. Every visual is drawn from code (gizmos), there are no asset files.

## Play

In the browser: <https://jokogames.com/rts/play/>. Installers that keep the game up to date, plain builds and the match server for Windows, Linux and macOS are on the [game's page](https://jokogames.com/rts/) and in the [latest release](https://github.com/jokogames/project-rts/releases/latest). The game and its pages speak French or English.

The first two players to connect to the match server get blue and red; later ones watch. The match runs once both slots are filled.

```powershell
./run.ps1 --solo       # against a simple AI
./run.ps1 -Clients 2   # a local match server and both players
./run.ps1 -Online      # on jokogames.com
./run.ps1 --lang fr    # French or English (default: the system's language)
./run.ps1 -Web         # in the browser, on a local match server
./run.ps1 -Test        # the tests
```

On Linux and macOS: `./run.sh --solo`, `./run.sh --clients 2`... The build is a release one unless
given `-Debug`; `-Help` lists every option. `--server ws://host:port/ws` plays on another server
(`?server=` in the page's address in the browser).

| Action | Mouse / keyboard | Touch |
|---|---|---|
| Select | Left click, or drag a box | Tap your unit (toggles) |
| Move | Right click | Tap the ground |
| Train infantry (100) / tank (300) | `Q` / `W` or the buttons | Buttons |
| Select whole army | `A` | |
| Deselect | `Esc` | |
| Restart after a win or loss | `R` | |

Units attack the nearest enemy in sight automatically. A move order takes priority over fighting, so you can retreat. You win by destroying the enemy HQ. Credits come in passively at +20/s.

## Code layout

- `src/sim.rs`: the pure, serializable simulation (units, combat, commands). It has unit tests (`cargo test`).
- `src/main.rs`: Bevy rendering, input (mouse and touch), HUD, and the placeholder AI.
- `src/net.rs`: the wire protocol between clients and the match server.
- `src/online.rs`: the client side of the network (one WebSocket, native and browser).
- `src/bin/red-server.rs`: the headless match server (one room, authoritative sim).
- `web/index.html`: the browser page around the wasm module.
- `deploy/`: the landing page and the scripts that put everything online.

More in [docs/](docs/README.md).

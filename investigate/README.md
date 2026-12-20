# Investigation for #82 (never merged)

`ptt-performance` here is main at 1fcf91a plus switches used only to find out why zooming measures differently off the screen:

- `--cloak`: the window cloaked, as before #78.
- `--only <scenario>`: one scenario.
- `--trace`: prints every message of the measured window with its time, and the time spent in our grid element.
- `--redraw-after-resize`, `--no-redraw-on-resize`: resize with a redraw asked for afterwards, or with none (`SWP_NOREDRAW`).
- `--full-speed`: opts the process out of Windows power throttling.

`measure.ps1` runs the placements in turns in the Windows VM; `busy-processor.ps1` measures paging while another process keeps one processor busy.

`logs/` holds what they printed on 2026-12-20. `make-evidence.sh` wrote `docs/validation/v04-zooming-placements-windows-vm.txt` on main from them, after these steps:

- unpack `logs/zooming-trace.log.gz` as `trace2.log` and `logs/paging-trace.log.gz` as `trace3.log` next to the script;
- split `logs/paging-blinking-power-busy.log` at its `####` lines into `part-trace4.log`, `part-speed-paging.log`, `part-speed-blinking.log`, `part-speed-zooming.log` and `part-spin.log`.

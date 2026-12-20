#!/usr/bin/env bash
set -euo pipefail
S=$(dirname "$0")
E="python3 -I $S/evidence.py"
cat "$S/evidence-header.txt"
echo '######## Part 1: all six scenarios, cloak, offscreen and show, two rounds'
$E plain "$S/logs/full-runs.log" --machine
cat <<'TEXT'

######## Part 2: zooming only (--only zooming --trace), three rounds
# "offscreen-redrawn" is the default placement with --redraw-after-resize: after each SetWindowPos the tool calls RedrawWindow(RDW_INVALIDATE) itself.
# "show-not-redrawn" is --show with --no-redraw-on-resize: SetWindowPos gets SWP_NOREDRAW.
# The waits are listed for round 1 and counted for rounds 2 and 3. The six runs of each placement, dev and release in turns, are summed up first:
TEXT
$E pooled "$S/trace2.log"
echo
$E zooming "$S/trace2.log"
cat <<'TEXT'
######## Part 3: the messages of two frames of part 2 (round 1, release), long after the first pass
# Indented messages are sent from inside the one above. "starts a frame" and "added to the frame" are how the tool's frame clock counted a WM_SIZE or WM_PAINT; the others are not counted.
TEXT
$E messages "$S/trace2.log"
echo '######## Part 4: paging only and blinking only (--only ... --trace), one round'
$E steady "$S/trace3.log" paging 28
$E plain "$S/part-trace4.log"
cat <<'TEXT'

######## Part 5: with Windows power throttling turned off for the process (--full-speed), one round, with --trace
# "...-full-speed" calls SetProcessInformation(ProcessPowerThrottling) with PROCESS_POWER_THROTTLING_EXECUTION_SPEED cleared; the tool printed that the call succeeded.
TEXT
$E plain "$S/part-speed-paging.log"
$E plain "$S/part-speed-blinking.log"
$E plain "$S/part-speed-zooming.log"
cat <<'TEXT'

######## Part 6: paging only, release, quiet and with another process keeping one processor busy, two rounds
# The other process is a hidden PowerShell running "while ($true) {}" (investigate/busy-processor.ps1); it was started 2 s before the two runs and stopped after them.
TEXT
$E plain "$S/part-spin.log"

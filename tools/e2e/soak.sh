#!/usr/bin/env bash
# Soak test (level 8): a long mock queue while RSS and CPU are sampled, then an
# idle window that must stay under 1% CPU.
#
#   tools/e2e/soak.sh                 # 30 min busy + 60 s idle (nightly)
#   SOAK_SECONDS=120 tools/e2e/soak.sh   # short local run
#
# Artifacts: target/e2e/soak/soak.csv, soak.log, summary.txt
set -euo pipefail
cd "$(dirname "$0")/../.."

SOAK_SECONDS="${SOAK_SECONDS:-1800}"
IDLE_SECONDS="${IDLE_SECONDS:-60}"
SAMPLE_SECONDS="${SAMPLE_SECONDS:-5}"
OUT="${OUT:-target/e2e/soak}"
CLI="${CLI:-target/debug/render-night}"
MOCK="${MOCK:-target/debug/rn-mock-blender}"

mkdir -p "$OUT"
CSV="$OUT/soak.csv"
echo "phase,t_s,rss_kb,cpu_pct" > "$CSV"

cpu_jiffies() { awk '{print $14+$15}' "/proc/$1/stat"; }
hz=$(getconf CLK_TCK)

# Frames per job: the slow mock scenario sleeps ~110 ms per frame, so one
# second of wall time is about 9 frames across the whole queue.
jobs=8
frames=$(( SOAK_SECONDS * 100 / 11 / jobs ))
[ "$frames" -lt 2 ] && frames=2

python3 - "$OUT/queue.json" "$(realpath tests/fixtures/eevee-basic.blend)" "$frames" "$jobs" <<'PY'
import json, sys
out, blend, frames, jobs = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
q = {"jobs": [{"id": f"soak-{i}", "blendPath": blend,
               "range": {"start": 1, "end": frames, "step": 1},
               "outputPattern": None} for i in range(jobs)]}
open(out, "w").write(json.dumps(q))
PY

sample() { # pid phase
    local pid=$1 phase=$2 start_cpu start_t cpu rss t
    start_cpu=$(cpu_jiffies "$pid" 2>/dev/null || echo 0)
    start_t=$(date +%s)
    while kill -0 "$pid" 2>/dev/null; do
        sleep "$SAMPLE_SECONDS"
        kill -0 "$pid" 2>/dev/null || break
        local now_cpu now_t
        now_cpu=$(cpu_jiffies "$pid" 2>/dev/null || echo "$start_cpu")
        now_t=$(date +%s)
        t=$(( now_t - start_t ))
        rss=$(awk '/VmRSS/{print $2}' "/proc/$pid/status" 2>/dev/null || echo 0)
        cpu=$(awk -v a="$start_cpu" -v b="$now_cpu" -v hz="$hz" -v dt="$( [ $t -gt 0 ] && echo $t || echo 1 )" \
              'BEGIN{printf "%.2f", (b-a)/hz/dt*100}')
        echo "$phase,$t,${rss:-0},$cpu" >> "$CSV"
    done
}

echo "[soak] busy phase: ${SOAK_SECONDS}s target, ${jobs} jobs x ${frames} frames"
RN_MOCK_SCENARIO=slow XDG_DATA_HOME="$OUT/state" "$CLI" \
    --queue "$OUT/queue.json" --blender "$MOCK" --post-action none \
    > "$OUT/soak.log" 2>&1 &
cli_pid=$!
sample "$cli_pid" busy
wait "$cli_pid"; cli_rc=$?
echo "[soak] cli rc=$cli_rc"

# Idle phase: the packaged GUI must idle under 1% CPU after a finished queue.
GUI="${GUI:-target/debug/render-night-gui}"
idle_cpu="n/a"
if [ -x "$GUI" ] && [ -x tools/e2e/xvfb-session.sh ]; then
    tools/e2e/xvfb-session.sh --display ":${RN_SOAK_DISPLAY_NUM:-98}" -- \
        python3 - "$GUI" "$OUT" "$IDLE_SECONDS" "$SAMPLE_SECONDS" <<'PY' >> "$CSV" 2>> "$OUT/soak.log"
import importlib.util, sys, time, os
from pathlib import Path
gui, out, idle_s, step = sys.argv[1], Path(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
spec = importlib.util.spec_from_file_location("g", "tools/e2e/gui-e2e.py")
g = importlib.util.module_from_spec(spec); spec.loader.exec_module(g)
display = os.environ.get("RN_SOAK_DISPLAY", ":98")
d = g.Driver(Path(gui), display, out / "idle", (1100, 700), mock=g.MOCK_BLENDER)
try:
    d.start()
    pid = d.proc.pid
    d.add_blend()
    d.click("btn-start-queue")
    # Finish one short queue, then measure an idle window.
    deadline = time.time() + 120
    while time.time() < deadline:
        st = d.state()
        jobs = st.get("jobs") or []
        if st.get("queue_status") == "Idle" and jobs and jobs[0].get("status") in ("Done", "Failed"):
            break
        time.sleep(0.5)
    else:
        print("idle phase: queue did not finish, measuring anyway", file=sys.stderr)
    time.sleep(3)
    hz = os.sysconf("SC_CLK_TCK")
    def jiff():
        parts = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
        return int(parts[11]) + int(parts[12])
    c0 = jiff(); t0 = time.time(); t_start = t0
    while time.time() - t_start < idle_s:
        time.sleep(step)
        c1 = jiff(); t1 = time.time()
        rss = [l.split()[1] for l in open(f"/proc/{pid}/status") if l.startswith("VmRSS")][0]
        print(f"idle,{int(t1-t_start)},{rss},{(c1-c0)/hz/(t1-t0)*100:.2f}", flush=True)
        c0, t0 = c1, t1
finally:
    d.stop(graceful=False)
PY
fi

# Summaries and assertions.
read -r busy_avg busy_max idle_max <<<"$(python3 - "$CSV" <<'PY'
import csv, sys
rows = list(csv.DictReader(open(sys.argv[1])))
busy = [float(r["cpu_pct"]) for r in rows if r["phase"] == "busy"]
idle = [float(r["cpu_pct"]) for r in rows if r["phase"] == "idle"]
avg = sum(busy) / len(busy) if busy else 0.0
print(f"{avg:.2f}", f"{max(busy) if busy else 0:.2f}", f"{max(idle) if idle else 0:.2f}")
PY
)"
rss_first=$(awk -F, '$1=="busy"{print $3; exit}' "$CSV")
rss_peak=$(awk -F, '$1=="busy"{if($3>m)m=$3}END{print m+0}' "$CSV")
{
    echo "soak_seconds=$SOAK_SECONDS samples=$(($(wc -l < "$CSV") - 1))"
    echo "busy_cpu_avg=${busy_avg}% busy_cpu_max=${busy_max}%"
    echo "idle_cpu_max=${idle_max}% (limit 1%)"
    echo "rss_first_kb=${rss_first} rss_peak_kb=${rss_peak}"
    echo "csv=$CSV log=$OUT/soak.log"
} | tee "$OUT/summary.txt"

fail=0
[ "$cli_rc" -eq 0 ] || { echo "FAIL busy queue exit code $cli_rc"; fail=1; }
python3 - "$CSV" <<'PY' || fail=1
import csv, sys
rows = list(csv.DictReader(open(sys.argv[1])))
idle = [float(r["cpu_pct"]) for r in rows if r["phase"] == "idle"]
if not idle:
    print("UNVERIFIED idle phase not measured"); sys.exit(0)
assert max(idle) < 1.0, f"idle CPU {max(idle)}% over 1%"
print("PASS idle CPU under 1%")
PY
exit "$fail"

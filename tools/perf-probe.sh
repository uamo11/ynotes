#!/usr/bin/env bash
# Memory per screen, Ultra RAM off and on, as in OpenManager's probe. The metric is the app's
# active memory: Java (Dalvik) + native heap allocations, median of 3 readings, minus the
# emulator-only GL pipe buffers (libOpenglSystemCommon), which do not exist on a phone.
# Budget: 20 MB per screen. Also: native heap by library and Java heap histograms.
set -u

PKG=uamo11.ynotes
ACT="$PKG/app.uamo.ynotes.MainActivity"
OUT=perf-probe
mkdir -p "$OUT"
REPORT="$OUT/report.txt"
CSV="$OUT/memory.csv"
: > "$REPORT"
echo "mode,screen,start_ms,threads,pss_kb,java_kb,native_kb,graphics_kb,dalvik_alloc_kb,native_alloc_kb,app_alloc_kb" > "$CSV"

log() { echo ">>> $*"; echo ">>> $*" >> "$REPORT"; }

stop_emulator() {
  adb emu kill > /dev/null 2>&1 || true
  sleep 3
  pkill -9 -f qemu-system > /dev/null 2>&1 || true
}
trap stop_emulator EXIT

timeout 120 adb wait-for-device
timeout 300 sh -c 'until [ "$(adb shell getprop sys.boot_completed | tr -d "\r")" = "1" ]; do sleep 2; done'
adb root > /dev/null 2>&1 || true
sleep 3
timeout 60 adb wait-for-device
for anim in window_animation_scale transition_animation_scale animator_duration_scale; do
  adb shell settings put global "$anim" 0
done

adb install -r -t "$(find apk -name '*probe*.apk' | head -n 1)"

# The probe build is the release build (no instrumentation): settings and notes are written
# directly in the app's files, as root.
DATA=/data/data/$PKG
owner_of_data() { adb shell stat -c %u:%g "$DATA" | tr -d '\r'; }

# settings -e theme X -e ultraRam Y (same arguments as the CiSettings helper)
THEME=AMOLED; ULTRA=false
settings() {
  while [ $# -gt 0 ]; do
    case "$1:$2" in
      -e:theme) THEME="$3" ;;
      -e:ultraRam) ULTRA="$3" ;;
      -e:seedNotes) SEED="$3" ;;
    esac
    shift 3
  done
  adb shell am force-stop "$PKG"
  adb shell mkdir -p "$DATA/shared_prefs"
  printf '%s\n' "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>" "<map>" \
    "<boolean name=\"HAS_SEEN_WELCOME\" value=\"true\" />" \
    "<string name=\"APP_THEME_V2\">$THEME</string>" \
    "<boolean name=\"ULTRA_RAM\" value=\"$ULTRA\" />" "</map>" > /tmp/yNotesPrefs.xml
  adb push /tmp/yNotesPrefs.xml "$DATA/shared_prefs/yNotesPrefs.xml" > /dev/null
  adb shell chown -R "$(owner_of_data)" "$DATA/shared_prefs"
  adb shell restorecon -R "$DATA/shared_prefs" > /dev/null 2>&1 || true
  if [ -n "${SEED:-}" ]; then
    # Let the app create its database, then insert the notes with sqlite3.
    adb shell am start -W -n "$ACT" > /dev/null; sleep 4; adb shell am force-stop "$PKG"
    python3 - "$SEED" > /tmp/seed.sql <<'PY'
import sys, time
n = int(sys.argv[1]); now = int(time.time() * 1000)
kinds = ["Compras", "Viaje", "Trabajo", "Ideas", "Recetas"]
print("BEGIN;")
for i in range(n):
    body = f"# Título {i}\n- [ ] tarea **importante** {i}\n- [x] hecha\nTexto con _cursiva_ y `código` número {i}."
    body = body.replace("'", "''")
    print("INSERT OR REPLACE INTO notes (id,title,body,isSecret,color,createdAt,updatedAt,isPinned,bookId,"
          "isDeleted,isBodyHidden,mediaFiles,expiresAt,isWidgetSpecial) VALUES "
          f"('seed-{i}','Nota {i}: {kinds[i % 5]}','{body}',0,0,{now - i * 60000},{now - i * 60000},"
          f"{1 if i < 3 else 0},NULL,0,0,'',NULL,0);")
print("COMMIT;")
PY
    adb push /tmp/seed.sql /data/local/tmp/seed.sql > /dev/null
    # adb shell joins its arguments into one remote command line: quote for the device's shell.
    adb shell "sqlite3 $DATA/databases/ynotes_database '.read /data/local/tmp/seed.sql'" || log "sqlite3 seeding failed"
    adb shell chown -R "$(owner_of_data)" "$DATA/databases"
    log "notes in database: $(adb shell "sqlite3 $DATA/databases/ynotes_database 'SELECT count(*) FROM notes'" | tr -d '\r')"
    SEED=""
  fi
}

# As a phone has it after install: dex verified and mapped from disk, not interpreted from an
# in-memory copy (which made the first screens measured ~70 MB heavier in PSS).
compile_app() {
  adb shell cmd package compile -m verify -f "$PKG" > /dev/null 2>&1 || true
}

LAST_START_MS="-"
start() {
  LAST_START_MS=$(adb shell am start -W -S -n "$ACT" "$@" | awk -F': ' '/TotalTime/ {gsub("\r", "", $2); print $2}')
}

measure() {
  local mode="$1" screen="$2" samples="" mi pid threads
  sleep 5
  pid=$(adb shell pidof "$PKG" | tr -d '\r' | awk '{print $1}')
  threads=$(adb shell ls /proc/$pid/task 2>/dev/null | wc -l | tr -d ' ')
  for i in 1 2 3; do
    [ "$i" -gt 1 ] && sleep 2
    mi=$(adb shell dumpsys meminfo "$PKG")
    { echo "=== [$mode] $screen ($i) ==="; echo "$mi" | grep -E "Native Heap|Dalvik Heap|^ *TOTAL|Java Heap:|Native Heap:|Graphics:|Views:"; echo; } >> "$REPORT"
    samples="$samples$(echo "$mi" | awk -v mode="$mode" -v scr="$screen" -v start="$LAST_START_MS" -v threads="${threads:-0}" '
      /^ *Native Heap / && !nh { nh=1; nalloc=$(NF-1) }
      /^ *Dalvik Heap / && !dh { dh=1; dalloc=$(NF-1) }
      /^ *TOTAL / && !tt { tt=1; total=$2 }
      /Java Heap:/ { java=$3 }
      /Native Heap:/ { native=$3 }
      /Graphics:/ { gfx=$2 }
      END { printf "%s,%s,%s,%s,%s,%s,%s,%s,%s,%s,%s\n", mode, scr, start, threads, total, java, native, gfx, dalloc, nalloc, dalloc+nalloc }')
"
  done
  printf "%s" "$samples" | grep -v '^$' | sort -t, -k11,11n | sed -n 2p >> "$CSV"
}

run_screens() {
  local mode="$1"
  start; measure "$mode" "Home (cold)"
  adb shell dumpsys gfxinfo "$PKG" reset > /dev/null
  for _ in 1 2 3 4 5 6; do adb shell input swipe 540 1800 540 300 150; sleep 0.3; done
  for _ in 1 2 3; do adb shell input swipe 540 300 540 1800 150; sleep 0.3; done
  { echo "=== [$mode] scroll frames ==="; adb shell dumpsys gfxinfo "$PKG" | grep -E "Total frames|Janky frames|50th|90th|99th"; echo; } | tee -a "$OUT/frames.txt" >> "$REPORT"
  LAST_START_MS="-"; measure "$mode" "Home (after scroll)"
  start --es navigate_route "editor/public/seed-5"; measure "$mode" "Editor"
  start --es navigate_route "settings/public"; measure "$mode" "Settings"
  start --es navigate_route "trash"; measure "$mode" "Trash"
}

log "Reference: scrolling the system Settings app (same emulator, software rendering)"
adb shell am start -W -S -a android.settings.SETTINGS > /dev/null 2>&1; sleep 4
adb shell dumpsys gfxinfo com.android.settings reset > /dev/null
for _ in 1 2 3 4 5 6; do adb shell input swipe 540 1800 540 300 150; sleep 0.3; done
for _ in 1 2 3; do adb shell input swipe 540 300 540 1800 150; sleep 0.3; done
{ echo "=== [reference: system Settings] scroll frames ==="; adb shell dumpsys gfxinfo com.android.settings | grep -E "Total frames|Janky frames|50th|90th|99th"; echo; } | tee -a "$OUT/frames.txt" >> "$REPORT"
adb shell am force-stop com.android.settings

log "Seeding 200 notes"
settings -e seedNotes 200 -e theme AMOLED -e ultraRam false

compile_app
log "Ultra RAM off"
settings -e ultraRam false
run_screens "normal"
log "Ultra RAM on"
settings -e ultraRam true
run_screens "ultra-ram"

log "Native heap by library (malloc debug, Ultra RAM on)"
adb shell setprop wrap.$PKG LIBC_DEBUG_MALLOC_OPTIONS=backtrace
for screen in home editor; do
  adb shell am force-stop "$PKG"
  if [ "$screen" = editor ]; then start --es navigate_route "editor/public/seed-5"; else start; fi
  sleep 10
  pid=$(adb shell pidof "$PKG" | tr -d '\r')
  if [ -n "$pid" ]; then
    timeout 120 adb shell am dumpheap -n "$pid" /data/local/tmp/nh_$screen.txt || echo "(native dump timed out: $screen)" >> "$REPORT"
    sleep 5
    adb pull /data/local/tmp/nh_$screen.txt "$OUT/native_heap_$screen.txt" > /dev/null 2>&1 || true
    { echo "=== Native heap: $screen ==="; python3 -I tools/native_heap_summary.py "$OUT/native_heap_$screen.txt" 25 2>&1; echo; } >> "$REPORT"
  fi
done
adb shell setprop wrap.$PKG "''"

log "Java heap histograms (Ultra RAM on)"
for screen in home editor settings; do
  case "$screen" in
    editor) start --es navigate_route "editor/public/seed-5" ;;
    settings) start --es navigate_route "settings/public" ;;
    *) start ;;
  esac
  sleep 6
  pid=$(adb shell pidof "$PKG" | tr -d '\r')
  timeout 120 adb shell am dumpheap "$pid" /data/local/tmp/$screen.hprof || echo "(java dump timed out: $screen)" >> "$REPORT"
  sleep 6
  adb pull /data/local/tmp/$screen.hprof "$OUT/$screen.hprof" > /dev/null 2>&1 || true
  { echo "=== Java heap: $screen ==="; python3 -I tools/hprof_summary.py "$OUT/$screen.hprof" 30 android.graphics.Bitmap 2>&1; echo; } >> "$REPORT"
done

adb logcat -d > "$OUT/logcat.txt"
grep -A 20 "FATAL EXCEPTION" "$OUT/logcat.txt" | head -60 >> "$REPORT" || true

# Device-equivalent: minus the emulator's GL pipe buffers (absent on real phones).
EMU_GL_KB=$(python3 -I tools/native_heap_summary.py "$OUT/native_heap_home.txt" 50 2>/dev/null \
  | awk '/^--- By owning/{f=1} f && /libOpenglSystemCommon.so/ {printf "%d", $1 * 1024; exit}')
EMU_GL_KB=${EMU_GL_KB:-0}
log "Emulator GL pipe (left out of device-equivalent): ${EMU_GL_KB} KB"
awk -F, -v emu="$EMU_GL_KB" 'NR==1 {print $0",device_kb,budget_20mb"; next}
  {d=$11-emu; printf "%s,%d,%s\n", $0, d, (d <= 20480 ? "OK" : "OVER")}' "$CSV" > "$CSV.tmp" && mv "$CSV.tmp" "$CSV"
echo
column -s, -t < "$CSV" | tee -a "$REPORT"

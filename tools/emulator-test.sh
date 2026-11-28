#!/usr/bin/env bash
# Runs on the CI emulator: installs the debug APK and its test APK, runs the instrumented tests
# (Rust search through JNI, AndroidKeyStore encryption), then launches the app, measures the cold
# start and takes screenshots. Any failed test or app crash fails the job.
set -euo pipefail

PKG=uamo11.ynotes
ACTIVITY="$PKG/app.uamo.ynotes.MainActivity"
OUT=ci-output
mkdir -p "$OUT/screenshots"

# Shut the emulator down ourselves: when it was resumed from a snapshot, the action's own
# shutdown can hang until the job times out (it did, for 18 minutes after all checks passed).
stop_emulator() {
  adb emu kill > /dev/null 2>&1 || true
  sleep 3
  pkill -9 -f qemu-system > /dev/null 2>&1 || true
}
trap stop_emulator EXIT

timeout 120 adb wait-for-device
timeout 300 sh -c 'until [ "$(adb shell getprop sys.boot_completed | tr -d "\r")" = "1" ]; do sleep 2; done'
for anim in window_animation_scale transition_animation_scale animator_duration_scale; do
  adb shell settings put global "$anim" 0
done

APP_APK=$(find apk -name '*debug.apk' ! -name '*androidTest*' | head -n 1)
TEST_APK=$(find apk -name '*androidTest*.apk' | head -n 1)
echo ">>> Installing $APP_APK and $TEST_APK"
adb install -r -t "$APP_APK"
adb install -r -t "$TEST_APK"
adb logcat -c

shot() {
  sleep "${2:-3}"
  adb exec-out screencap -p > "$OUT/screenshots/$1.png"
  echo ">>> Screenshot $1.png"
}

# 1. First launch: welcome screen.
adb shell am start -W -S -n "$ACTIVITY" | tee "$OUT/cold-start.txt"
shot 01_welcome

# 2. Instrumented tests (they also seed sample notes and skip the welcome screen).
echo ">>> Instrumented tests"
RUNNER="$PKG.test/androidx.test.runner.AndroidJUnitRunner"
adb shell am instrument -w -r -e notAnnotation app.uamo.ynotes.CiOnly "$RUNNER" | tee "$OUT/instrumentation.txt"
if ! grep -q "^OK (" "$OUT/instrumentation.txt"; then
  echo "::error::Instrumented tests failed"
  adb logcat -d > "$OUT/logcat.txt"
  exit 1
fi

# Switches theme / Ultra RAM through the CiSettings helper (it also stops the app).
settings() {
  adb shell am instrument -w -e class app.uamo.ynotes.CiSettings "$@" "$RUNNER" > /dev/null
}

# Memory of the running app: Java + native heap in KB (median of 3 readings).
heap_kb() {
  local values=()
  for _ in 1 2 3; do
    sleep 2
    values+=("$(adb shell dumpsys meminfo "$PKG" | awk '/Java Heap:/{j=$3} /Native Heap:/{n=$3} END{print j+n}')")
  done
  printf '%s\n' "${values[@]}" | sort -n | sed -n 2p
}

# 3. Home screen in the three themes, cold start measured again.
for theme in AMOLED GRAY WHITE; do
  settings -e theme "$theme" -e ultraRam false
  adb shell am start -W -S -n "$ACTIVITY" | tee -a "$OUT/cold-start.txt"
  shot "02_home_${theme,,}"
done
adb shell dumpsys gfxinfo "$PKG" | grep -E "Total frames|Janky frames|percentile" > "$OUT/frames.txt" || true

# 4. Ultra RAM off vs on, same theme and notes.
settings -e theme AMOLED -e ultraRam false
adb shell am start -W -S -n "$ACTIVITY" > /dev/null
NORMAL=$(heap_kb)
settings -e theme AMOLED -e ultraRam true
adb shell am start -W -S -n "$ACTIVITY" > /dev/null
ULTRA=$(heap_kb)
shot 03_home_ultra_ram 1
{
  echo "Java+Native heap, home screen (KB, median of 3)"
  echo "Normal:    $NORMAL"
  echo "Ultra RAM: $ULTRA"
} | tee "$OUT/memory.txt"

adb logcat -d > "$OUT/logcat.txt"
if grep -E "FATAL EXCEPTION|AndroidRuntime: Process: $PKG" "$OUT/logcat.txt"; then
  echo "::error::The app crashed (see logcat.txt)"
  exit 1
fi
if [ -z "$(adb shell pidof "$PKG" | tr -d '\r')" ]; then
  echo "::error::The app is not running after launch"
  exit 1
fi
echo ">>> All emulator checks passed"

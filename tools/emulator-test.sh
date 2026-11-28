#!/usr/bin/env bash
# Runs on the CI emulator: installs the debug APK and its test APK, runs the instrumented tests
# (Rust search through JNI, AndroidKeyStore encryption), then launches the app, measures the cold
# start and takes screenshots. Any failed test or app crash fails the job.
set -euo pipefail

PKG=uamo11.ynotes
ACTIVITY="$PKG/app.uamo.ynotes.MainActivity"
OUT=ci-output
mkdir -p "$OUT/screenshots"

adb wait-for-device
until [ "$(adb shell getprop sys.boot_completed | tr -d '\r')" = "1" ]; do sleep 2; done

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
adb shell am instrument -w -r "$PKG.test/androidx.test.runner.AndroidJUnitRunner" | tee "$OUT/instrumentation.txt"
if ! grep -q "^OK (" "$OUT/instrumentation.txt"; then
  echo "::error::Instrumented tests failed"
  adb logcat -d > "$OUT/logcat.txt"
  exit 1
fi

# 3. Home screen with notes, cold start measured again.
adb shell am start -W -S -n "$ACTIVITY" | tee -a "$OUT/cold-start.txt"
shot 02_home
adb shell dumpsys meminfo "$PKG" | grep -E "TOTAL PSS|TOTAL RSS|Native Heap|Java Heap" > "$OUT/memory.txt" || true
adb shell dumpsys gfxinfo "$PKG" | grep -E "Total frames|Janky frames|percentile" > "$OUT/frames.txt" || true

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

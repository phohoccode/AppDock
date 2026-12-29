#!/usr/bin/env bash
set -euo pipefail

ANDROID_SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

PLATFORM_JAR="$(ls -1 "$ANDROID_SDK"/platforms/android-*/android.jar | sort -V | tail -n1)"
D8="$(ls -1 "$ANDROID_SDK"/build-tools/*/d8 | sort -V | tail -n1)"

mkdir -p "$ROOT/build/classes" "$ROOT/dist"
javac --release 11 -cp "$PLATFORM_JAR" -d "$ROOT/build/classes" "$ROOT/src/io/appdock/helper/AppDockHelper.java"
find "$ROOT/build/classes" -name '*.class' -print0 | xargs -0 "$D8" --min-api 24 --output "$ROOT/dist"
mv -f "$ROOT/dist/classes.dex" "$ROOT/dist/appdock-helper.dex"
sha256sum "$ROOT/dist/appdock-helper.dex" > "$ROOT/dist/appdock-helper.dex.sha256"
cat "$ROOT/dist/appdock-helper.dex.sha256"

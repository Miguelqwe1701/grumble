#!/usr/bin/env bash
# Tries the app on a running emulator: ./test.sh OUT_DIR. Pictures and logs go there.
set -uo pipefail
cd "$(dirname "$0")"
OUT=$1; mkdir -p "$OUT"
APP=com.migood.grumble
FAILED=0
shot() { adb exec-out screencap -p > "$OUT/$1.png"; }
bad() { echo "FAILED: $*" | tee -a "$OUT/result.txt"; FAILED=1; }
ok() { echo "ok: $*" | tee -a "$OUT/result.txt"; }
# The middle of the thing with this text or description.
find_it() {
    adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; adb exec-out cat /sdcard/ui.xml > "$OUT/ui.xml"
    python3 - "$1" "$OUT/ui.xml" <<'P'
import re,sys
for n in re.findall(r'<node [^>]*>',open(sys.argv[2]).read()):
    if f'text="{sys.argv[1]}"' in n or f'content-desc="{sys.argv[1]}"' in n:
        a,b,c,d=map(int,re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',n).groups()); print((a+c)//2,(b+d)//2); break
P
}
press() { local at; at=$(find_it "$1"); [ -n "$at" ] && adb shell input tap $at || bad "no button $1"; }
# Where his windows are: left top right bottom, one line each.
him() { adb shell dumpsys window windows | awk '/Window #/{on=/Grumble/} on&&/ frame=| mFrame=/{print}' | grep -oE '(m?[Ff]rame)=\[-?[0-9]+,-?[0-9]+\]\[-?[0-9]+,-?[0-9]+\]' | sed -E 's/.*=\[(-?[0-9]+),(-?[0-9]+)\]\[(-?[0-9]+),(-?[0-9]+)\]/\1 \2 \3 \4/'; }

# The pretend phone is slow at first, and then says so in a big window. Not today.
adb shell settings put global hide_error_dialogs 1; sleep 15; adb shell am broadcast -a android.intent.action.CLOSE_SYSTEM_DIALOGS >/dev/null
adb install -r build/Grumble.apk || bad install
adb logcat -c
adb shell am start -W -n $APP/.MainActivity >/dev/null; sleep 3; shot 1-before
adb shell appops set $APP SYSTEM_ALERT_WINDOW allow
adb shell pm grant $APP android.permission.POST_NOTIFICATIONS
sleep 1; press "Wake him up"; sleep 1.5; shot 2-awake; sleep 3; shot 3-later
[ -n "$(him)" ] && ok "he is on the screen: $(him | tr '\n' ';')" || bad "he is not on the screen"
press pizza; sleep 0.6; shot 4-pizza; sleep 2.5; shot 5-eating; sleep 5; shot 6-after
adb shell input keyevent HOME; sleep 1.5; shot 7-home
read -r l t r b <<<"$(him | awk '$4-$2>120' | head -1)"
if [ -n "${b:-}" ]; then
    x=$(((l+r)/2)); y=$(((t+b)/2))
    adb shell input tap $x $y; sleep 0.5; shot 8-pet
    adb shell input swipe $x $y $((x>500?x-300:x+300)) 500 350; sleep 0.25; shot 9-thrown; sleep 0.6; shot 10-flying
fi
sleep 4
# Film a slow drag and a throw, with the finger shown. He has to stay on the finger.
adb shell settings put system show_touches 1
film() {
  adb shell screenrecord --time-limit 7 --size 540x1200 /sdcard/$1.mp4 & sleep 1.5
  read -r l t r b <<<"$(him | awk '$4-$2>120' | head -1)"; x=$(((l+r)/2)); y=$(((t+b)/2)); to=$((x>540?200:880))
  adb shell input swipe $x $y $to 900 1500; sleep 1
  wait $!; adb pull /sdcard/$1.mp4 "$OUT/$1.mp4" >/dev/null || bad "no film $1"
}
adb shell settings put global window_animation_scale 1; film drag; sleep 2
adb shell settings put global window_animation_scale 0; film drag-still; adb shell settings put global window_animation_scale 1
adb shell settings put system show_touches 0
adb shell settings put system accelerometer_rotation 0; adb shell settings put system user_rotation 1
adb shell am start -W -n $APP/.MainActivity >/dev/null; sleep 5; shot 11-sideways
# Turn it a few times: he has to be on the screen every time. It is 1080 by 2400.
inside() { him | awk -v w=$1 -v h=$2 '{n++} $1<-150||$3>w+150||$2<0||$4>h+20{bad=1} END{exit !(n&&!bad)}'; }
for turn in 1 0 1 0; do
  adb shell settings put system user_rotation $turn; sleep 5
  if [ $turn = 1 ]; then inside 2400 1080; else inside 1080 2400; fi && ok "turned to $turn: $(him | tr '\n' ';')" || bad "lost after turning to $turn: $(him | tr '\n' ';')"
done
a=$(adb shell cat /proc/\$\(pidof $APP\)/stat | awk '{print $14+$15}'); sleep 20; b=$(adb shell cat /proc/\$\(pidof $APP\)/stat | awk '{print $14+$15}')
ok "processor: $(((b-a)/20))% of one core over 20 seconds"
adb shell dumpsys meminfo $APP | grep -E "TOTAL PSS|TOTAL:" | tee -a "$OUT/result.txt"
press "Nobody"; sleep 1; press "Same as the first"; sleep 4; shot 12-two; sleep 6; shot 13-two
[ "$(him | awk '$4-$2>200' | wc -l)" = 2 ] && ok "two of them" || bad "not two of them: $(him | tr '\n' ';')"
press "Hide him"; sleep 1.5; [ -z "$(him)" ] && ok "hidden" || bad "still there after hiding"
adb logcat -d -v brief | grep -E "AndroidRuntime|DEBUG  |RustPanic|$APP" | tail -120 > "$OUT/log.txt"
grep -q "FATAL EXCEPTION\|Fatal signal" "$OUT/log.txt" && bad "it crashed, see log.txt"
exit $FAILED

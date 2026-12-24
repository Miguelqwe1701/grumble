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
adb shell dumpsys window windows | grep -A12 "Grumble}" | grep -q NO_MOVE_ANIMATION && ok "no sliding" || bad "Android slides his window"
press pizza; sleep 0.6; shot 4-pizza; sleep 2.5; shot 5-eating; sleep 5; shot 6-after

# He may only bring pictures after a yes.
adb shell input swipe 540 1500 540 400 400; sleep 1.5
[ -z "$(find_it 'Bring one now')" ] && ok "pictures are off at first" || bad "pictures are on without asking"
press "Let him bring pictures"; sleep 1.5; adb shell input swipe 540 1500 540 900 400; sleep 1; shot 20-pictures
gift() { adb shell dumpsys window windows | awk '/Window #/{on=/His picture/} on&&/ frame=| mFrame=/{print}' | grep -oE ' m?[Ff]rame=\[-?[0-9]+,-?[0-9]+\]\[-?[0-9]+,-?[0-9]+\]' | tail -1 | sed 's/.*=//' | tr '][,' '   '; }
press "Bring one now"; for k in $(seq 40); do sleep 0.7; read -r l t r b <<<"$(gift)"; [ "${l:--9999}" -gt -900 ] && [ "$l" -lt 1080 ] && break; done
sleep 0.4; shot 21-pushing; sleep 5; shot 22-brought; read -r l t r b <<<"$(gift)"
[ -n "${b:-}" ] && [ "$l" -ge -3 ] && [ "$r" -le 1083 ] && ok "he brought a picture: $l $t $r $b" || bad "no picture: $(gift)"
if [ -n "${b:-}" ]; then
    adb shell input swipe $(((l+r)/2)) $(((t+b)/2)) 540 900 500; sleep 1; read -r l t r b <<<"$(gift)"; [ "$t" -lt 1300 ] && ok "moved the picture" || bad "it did not move: $l $t"
    adb shell input tap $((r-44)) $((t+44)); sleep 1; [ -z "$(gift)" ] && ok "closed the picture" || bad "the X does not work"
fi
# Give him a photo with Android's picker. The picker looks different on every phone, so this is only a try.
adb push ../src-tauri/icons/icon.png /sdcard/Pictures/test.png >/dev/null; adb shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Pictures/test.png >/dev/null; sleep 2
press "Pick photos for him"; sleep 5; shot 23-picker
at=$(find_it none; python3 -c "
import re
for n in re.findall(r'<node [^>]*>',open('$OUT/ui.xml').read()):
    if re.search(r'content-desc=\"(Photo|Media|Image)[^\"]*(taken|item)',n):
        a,b,c,d=map(int,re.search(r'bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]\"',n).groups()); print((a+c)//2,(b+d)//2); break")
[ -n "$at" ] && adb shell input tap $at; sleep 2; shot 24-picked
for word in "Add (1)" "Done" "Add" "Add 1"; do at=$(find_it "$word"); [ -n "$at" ] && { adb shell input tap $at; break; }; done; sleep 3; shot 25-photo
adb shell dumpsys activity top | grep -q "He has 1 photo" ; echo "photos: $(adb shell run-as $APP ls no_backup/pictures 2>&1 | head -2)" >> "$OUT/result.txt"

# The keyboard: he has to stand on it, not on the keys.
adb shell settings put secure show_ime_with_hard_keyboard 1
adb shell am start -W -a android.intent.action.INSERT -t vnd.android.cursor.dir/contact >/dev/null; sleep 5
find_it none; field=$(grep -oE 'class="android.widget.EditText"[^>]*' "$OUT/ui.xml" | head -1 | grep -oE '\[[0-9]+,[0-9]+\]\[[0-9]+,[0-9]+\]' | tr '][,' '   ')
read -r l t r b <<<"$field"; [ -n "$l" ] && adb shell input tap $(((l+r)/2)) $(((t+b)/2)); sleep 4
keys=$(adb shell dumpsys window | grep -oE 'type=ime frame=\[0,[0-9]+\]\[[0-9]+,[0-9]+\] visible(Frame=[^ ]+ visible)?=true' | grep -oE 'frame=\[0,[0-9]+' | head -1 | grep -oE '[0-9]+$')
sleep 2; shot 30-keyboard; feet=$(him | awk '$4-$2>120{print $4}' | sort -n | tail -1)
[ -n "$keys" ] && [ "${feet:-9999}" -le $((keys+20)) ] && ok "he is on the keyboard: his feet $feet, the keys start at $keys" || bad "he is on the keys: feet ${feet:-?}, keys ${keys:-not open}"
sleep 9; shot 31-typing
adb shell input keyevent BACK; sleep 1; adb shell input keyevent HOME
for k in $(seq 30); do feet=$(him | awk '$4-$2>120{print $4}' | sort -n | tail -1); [ "${feet:-0}" -gt 2200 ] && break; sleep 1; done
[ "${feet:-0}" -gt 2200 ] && ok "back on the ground" || bad "he stayed up at ${feet:-?}"

# The battery.
adb shell dumpsys battery unplug; adb shell dumpsys battery set level 15; sleep 2.5; shot 32-battery
adb shell dumpsys battery set ac 1; sleep 2.5; shot 33-charging; adb shell dumpsys battery reset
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
film drag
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
press "No hat"; sleep 1; press "Wizard hat"; sleep 1; shot 40-hat; sleep 4; shot 41-hat; read -r l t r b <<<"$(him | head -1)"; adb shell input swipe $(((l+r)/2)) $(((t+b)/2)) 540 900 600; shot 42-hat; sleep 5
press "Hide him"; sleep 1.5; [ -z "$(him)" ] && ok "hidden" || bad "still there after hiding"
adb logcat -d -v brief | grep -E "AndroidRuntime|DEBUG  |RustPanic|$APP" | tail -120 > "$OUT/log.txt"
grep -qE "Process: $APP|Fatal signal.*migood" "$OUT/log.txt" && bad "it crashed, see log.txt"
exit $FAILED

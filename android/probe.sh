#!/usr/bin/env bash
APP=com.migood.grumble
adb shell settings put global hide_error_dialogs 1; sleep 12
adb shell settings put secure show_ime_with_hard_keyboard 1
adb install -r build/Grumble.apk
adb shell appops set $APP SYSTEM_ALERT_WINDOW allow; adb shell pm grant $APP android.permission.POST_NOTIFICATIONS 2>/dev/null
adb shell am start -W -n $APP/.MainActivity >/dev/null; sleep 3
for try in 1 2 3; do
  adb shell uiautomator dump /sdcard/u.xml >/dev/null; b=$(adb shell cat /sdcard/u.xml | grep -oE 'text="Wake him up"[^>]*bounds="[^"]*"' | grep -oE '\[[0-9]+,[0-9]+\]\[[0-9]+,[0-9]+\]' | tr '][,' '   ')
  [ -n "$b" ] && { read -r l t r d <<<"$b"; adb shell input tap $(((l+r)/2)) $(((t+d)/2)); break; }; sleep 3
done
sleep 4; echo "::notice title=closed $1::$(adb logcat -d -s PROBE | grep ime= | sed 's/.*PROBE[^:]*: //' | tail -12 | tr '\n' '|')"
adb logcat -c
adb shell am start -W -a android.intent.action.INSERT -t vnd.android.cursor.dir/contact >/dev/null || true
sleep 4
adb shell dumpsys input_method | grep -E "mInputShown" | head -2
adb shell uiautomator dump /sdcard/u.xml >/dev/null; e=$(adb shell cat /sdcard/u.xml | grep -oE 'class="android.widget.EditText"[^>]*bounds="[^"]*"' | head -1 | grep -oE '\[[0-9]+,[0-9]+\]\[[0-9]+,[0-9]+\]' | tr '][,' '   ')
read -r l t r d <<<"$e"; [ -n "$l" ] && adb shell input tap $(((l+r)/2)) $(((t+d)/2)); sleep 4
echo "::notice title=open $1::$(adb shell dumpsys input_method | grep -oE 'mInputShown=[a-z]+' | head -1) $(adb shell dumpsys window InputMethod | grep -oE ' frame=\[[^ ]*' | head -1) $(adb logcat -d -s PROBE | grep ime= | sed 's/.*PROBE[^:]*: //' | tail -24 | tr '\n' '|')"
echo "::notice title=source $1::$(adb shell dumpsys window displays | grep -iE 'type=ime|ITYPE_IME' | head -6 | tr '\n' '|') $(adb shell dumpsys window | grep -iE 'imeLayeringTarget|imeInputTarget|imeControlTarget' | head -5 | tr '\n' '|')"
adb logcat -c; adb shell input keyevent BACK; sleep 3
echo "::notice title=shut again $1::$(adb logcat -d -s PROBE | grep ime= | sed 's/.*PROBE[^:]*: //' | tail -14 | tr '\n' '|')"

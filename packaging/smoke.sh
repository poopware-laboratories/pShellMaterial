#!/bin/sh
# Starts the installed shell without a screen and fails on any QML or Python error.
set -u
export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/tmp}" HOME="${HOME:-/tmp}"
bad=0
for mode in "" "--session" "--app settings" "--greeter --state /tmp/greeter"; do
	# shellcheck disable=SC2086
	timeout -k 5 "${SECONDS_EACH:-20}" dbus-run-session ${DBUS_CONFIG:+--config-file="$DBUS_CONFIG"} pshellmaterial $mode >/tmp/smoke.log 2>&1; rc=$?
	# 124 and 143 (BusyBox) both mean it was still running when the time was up.
	if { [ $rc -ne 124 ] && [ $rc -ne 143 ]; } || grep -Ei 'traceback|is not installed|is not a type|unavailable|cannot load|referenceerror|typeerror|no module' /tmp/smoke.log; then
		echo "FAIL ${mode:-preview} (exit $rc)"; tail -15 /tmp/smoke.log; bad=1
	else
		echo "ok   ${mode:-preview}"
	fi
done
exit $bad

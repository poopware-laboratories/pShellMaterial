import QtQuick
import "../Apps/settings/parts"
Column {
    readonly property bool ready: Lock.secure
    spacing: 24
    function back() { if (!unlock.step) return false; unlock.cancel(); return true }
    Unlock { id: unlock }
    Loader { width: parent.width; active: Lock.hasReader; visible: active; sourceComponent: Fingers {} }
}

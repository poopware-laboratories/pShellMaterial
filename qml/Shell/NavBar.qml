import QtQuick
import M3
// Gesture pill. Up: home. Up and hold: recents. Sideways: previous app.
Item {
    id: root
    required property var shell
    property color ink: Theme.text
    height: 28
    Rectangle {
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 9 }
        width: 120; height: 5; radius: 2.5
        color: root.ink
        opacity: Theme.cfg.pill ? 0.8 : 0
    }
    MouseArea {
        id: area
        anchors.fill: parent
        preventStealing: true
        property point start
        property string mode: ""
        property real up: 0
        onPressed: e => { start = Qt.point(e.x, e.y); mode = ""; up = 0 }
        onPositionChanged: e => {
            const dx = e.x - start.x
            up = start.y - e.y
            if (!mode && Math.max(Math.abs(dx), up) > 12) mode = up >= Math.abs(dx) ? "up" : "side"
            if (mode === "up") {
                hold.restart()
                if (root.shell.activeWid >= 0) root.shell.navDrag = Math.max(0, Math.min(1, up / (root.shell.height * 0.55)))
                else if (!root.shell.recentsOpen) root.shell.dragDrawer(up / (root.shell.height * 0.6))
            }
        }
        onReleased: e => {
            hold.stop()
            if (mode === "side" && Math.abs(e.x - start.x) > 60) root.shell.switchApp(e.x < start.x ? 1 : -1)
            else if (mode === "up") root.shell.finishUp(up)
            mode = ""
        }
        onCanceled: { hold.stop(); root.shell.finishUp(0) }
        // Finger rested mid-swipe: open recents right away, as Android does.
        Timer { id: hold; interval: 220; onTriggered: if (area.up > 90 && (root.shell.activeWid >= 0 || root.shell.drawer < 0.5)) { area.mode = "done"; root.shell.openRecents() } }
    }
}

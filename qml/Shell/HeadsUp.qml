import QtQuick
import M3
// The newest notification, dropping in from the top for a few seconds.
Item {
    id: root
    required property var shell
    property var note: null
    property bool shown: false
    function show(n) { note = n; shown = true; card.y = Qt.binding(() => root.rest); if (n.urgency === 2) hide.stop(); else hide.restart() }
    readonly property real rest: shown ? shell.barHeight + 6 : -card.height - 20
    anchors.fill: parent
    visible: card.y > -card.height - 10
    Timer { id: hide; interval: 5000; onTriggered: root.shown = false }
    NoteCard {
        id: card
        note: root.note
        x: root.shell.wide ? parent.width - width - 10 : 12; width: root.shell.wide ? 400 : parent.width - 24
        y: root.rest
        radius: 28
        border { width: 1; color: Theme.outlineVariant }
        Behavior on y { enabled: !drag.active; NumberAnimation { duration: Theme.medium; easing.type: Easing.OutCubic } }
        onOpened: { root.shown = false; root.shell.openNote(root.note) }
        onActionTaken: key => { root.shown = false; root.shell.noteAction(root.note, key) }
        DragHandler {
            id: drag
            xAxis.enabled: false
            yAxis.maximum: root.shell.barHeight + 6
            onActiveChanged: if (!active) { if (card.y < root.shell.barHeight - 14) root.shown = false; card.y = Qt.binding(() => root.rest) }
        }
    }
}

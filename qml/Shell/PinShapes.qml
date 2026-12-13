import QtQuick
import M3
// Typed digits as small shapes: each one pops in with its own outline.
Row {
    id: root
    property int count
    property bool wrong: false
    height: 28; spacing: 10
    readonly property var kinds: [[4, 0.09], [9, 0.07], [6, 0.1], [3, 0.12], [12, 0.06], [5, 0.1], [8, 0.08], [7, 0.1]]
    transform: Translate { id: shift }
    SequentialAnimation {
        id: shake
        loops: 2
        NumberAnimation { target: shift; property: "x"; to: 14; duration: 50 }
        NumberAnimation { target: shift; property: "x"; to: -14; duration: 90 }
        NumberAnimation { target: shift; property: "x"; to: 0; duration: 50 }
    }
    onWrongChanged: if (wrong) shake.start()
    Repeater {
        model: root.count
        Cookie {
            required property int index
            width: 24; height: 24
            anchors.verticalCenter: parent.verticalCenter
            lobes: root.kinds[index % 8][0]; depth: root.kinds[index % 8][1]
            color: root.wrong ? Theme.error : Theme.primary
            scale: 0
            Component.onCompleted: scale = 1
            Behavior on scale { NumberAnimation { duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springyFast } }
        }
    }
}

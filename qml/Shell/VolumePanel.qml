import QtQuick
import M3
// Slides in beside the buttons when the volume changes.
Item {
    id: root
    property bool shown: false
    width: 60; height: 240
    anchors { right: parent.right; verticalCenter: parent.verticalCenter; verticalCenterOffset: -80 }
    visible: slide.x < 80
    Connections { target: Power; function onVolumePressed() { root.shown = true; hide.restart() } }
    Timer { id: hide; interval: 2200; onTriggered: root.shown = false }
    transform: Translate { id: slide; x: root.shown ? -12 : 80; Behavior on x { NumberAnimation { duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springy } } }
    Rectangle {
        anchors.fill: parent
        radius: 30; color: Theme.container
        Rectangle {
            id: track
            x: 8; y: 8; width: 44; height: parent.height - 64; radius: 22
            color: Theme.secondaryContainer
            clip: true
            readonly property real level: Power.muted ? 0 : Math.max(0, Power.volume)
            Rectangle {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                height: parent.height * track.level
                radius: Math.min(22, height / 2)
                color: Theme.primary
                Behavior on height { NumberAnimation { duration: Theme.fast } }
            }
            MouseArea {
                anchors.fill: parent
                preventStealing: true
                function set(y) { Power.setVolume(Math.max(0, Math.min(1, 1 - y / height))); hide.restart() }
                onPressed: e => set(e.y)
                onPositionChanged: e => set(e.y)
            }
        }
        IconButton {
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 4 }
            icon: Power.volume < 0 || Power.muted || Power.volume === 0 ? "volume_off" : "volume_up"
            onClicked: { Power.setMuted(!Power.muted); hide.restart() }
        }
    }
}

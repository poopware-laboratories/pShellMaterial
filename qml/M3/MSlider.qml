import QtQuick
// Material 3 Expressive slider: thick track, bar handle.
Item {
    id: root
    property real value: 0.5
    property string icon
    signal moved(real v)
    signal released()
    implicitHeight: 48; implicitWidth: 200
    readonly property real split: 8 + value * (width - 16)
    property bool available: true
    opacity: available ? 1 : 0.4
    Rectangle {
        y: 4; height: parent.height - 8; width: Math.max(0, root.split - 6)
        topLeftRadius: 16; bottomLeftRadius: 16; topRightRadius: 4; bottomRightRadius: 4
        color: Theme.primary
        MIcon { x: 10; anchors.verticalCenter: parent.verticalCenter; visible: root.icon !== "" && parent.width > 40; name: root.icon; size: 22; color: Theme.primaryInk }
    }
    Rectangle {
        x: root.split - 2; width: 4; height: parent.height; radius: 2
        color: Theme.primary
    }
    Rectangle {
        x: root.split + 6; y: 4; height: parent.height - 8; width: Math.max(0, root.width - x)
        topLeftRadius: 4; bottomLeftRadius: 4; topRightRadius: 16; bottomRightRadius: 16
        color: Theme.secondaryContainer
    }
    MouseArea {
        anchors.fill: parent
        preventStealing: true
        enabled: root.available
        function set(x) { root.moved(Math.max(0, Math.min(1, (x - 8) / (width - 16)))) }
        onPressed: e => set(e.x)
        onPositionChanged: e => set(e.x)
        onReleased: root.released()
    }
}

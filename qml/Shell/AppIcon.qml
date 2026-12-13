import QtQuick
import M3
Item {
    id: root
    property var app
    property bool showLabel: Theme.cfg.labels
    property real iconSize: Theme.cfg.iconSize
    readonly property bool themed: Theme.cfg.themedIcons && !(app && app.always)
    readonly property bool picture: !themed && !!(app && app.image)
    signal launch(rect origin)
    signal menu(real cx, real top)
    implicitWidth: 80
    implicitHeight: showLabel ? iconSize + 28 : iconSize
    Accessible.role: Accessible.Button
    Accessible.name: app ? app.name : ""

    Item {
        id: plate
        width: root.iconSize; height: width
        anchors.horizontalCenter: parent.horizontalCenter
        scale: area.pressed ? 0.9 : 1
        Behavior on scale { NumberAnimation { duration: Theme.fast } }
        IconPlate {
            anchors.fill: parent
            visible: !root.picture
            color: root.themed ? (Theme.dark ? Theme.secondaryContainer : Theme.primaryContainer) : root.app && root.app.shownColor || "transparent"
            MIcon {
                anchors.centerIn: parent
                name: root.app ? root.app.shownGlyph : ""
                size: root.iconSize * 0.5
                color: root.themed ? (Theme.dark ? Theme.secondaryContainerInk : Theme.primaryContainerInk) : "white"
            }
        }
        Image {
            anchors.fill: parent
            visible: root.picture
            source: root.picture ? root.app.image : ""
            sourceSize: Qt.size(Math.ceil(root.iconSize * Screen.devicePixelRatio), Math.ceil(root.iconSize * Screen.devicePixelRatio))
        }
    }
    Label {
        visible: root.showLabel
        anchors { top: plate.bottom; topMargin: 6; horizontalCenter: parent.horizontalCenter }
        width: parent.width - 4
        horizontalAlignment: Text.AlignHCenter
        text: root.app ? root.app.name : ""
        size: 12
    }
    MouseArea {
        id: area
        anchors.fill: parent
        onClicked: root.launch(plate.mapToItem(null, 0, 0, plate.width, plate.height))
        onPressAndHold: { const p = plate.mapToItem(null, plate.width / 2, 0); root.menu(p.x, p.y) }
    }
}

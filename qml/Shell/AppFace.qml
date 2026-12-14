import QtQuick
import M3
// What an icon looks like, without its name and its touch area.
Item {
    id: root
    property var app
    readonly property bool themed: Theme.cfg.themedIcons && !(app && app.always)
    readonly property bool picture: !themed && !!(app && app.image)
    IconPlate {
        anchors.fill: parent
        visible: !root.picture
        color: root.themed ? (Theme.dark ? Theme.secondaryContainer : Theme.primaryContainer) : root.app && root.app.shownColor || "transparent"
        MIcon {
            anchors.centerIn: parent
            name: root.app ? root.app.shownGlyph : ""
            size: root.width * 0.5
            color: root.themed ? (Theme.dark ? Theme.secondaryContainerInk : Theme.primaryContainerInk) : "white"
        }
    }
    Image {
        anchors.fill: parent
        visible: root.picture
        source: root.picture ? root.app.image : ""
        sourceSize: Qt.size(Math.ceil(root.width * Screen.devicePixelRatio), Math.ceil(root.width * Screen.devicePixelRatio))
    }
}

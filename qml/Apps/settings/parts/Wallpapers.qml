import QtQuick
import M3
import "../../../Shell"
// The built-in wallpapers as small live pictures in the current colours.
Rectangle {
    id: root
    readonly property int across: Math.max(3, Math.floor((width - 20) / 116))
    width: parent ? parent.width : 0; height: grid.height + 32; radius: 4
    color: Theme.containerLow
    Grid {
        id: grid
        x: 16; y: 16; columns: root.across; columnSpacing: 10; rowSpacing: 12
        Repeater {
            model: [["bloom", "Bloom"], ["arches", "Arches"], ["waves", "Waves"], ["dunes", "Dunes"], ["orbit", "Orbit"], ["petals", "Petals"], ["sunrise", "Sunrise"], ["plain", "Plain"]]
            Item {
                id: pick
                required property var modelData
                readonly property bool on: Theme.cfg.wallpaper === modelData[0]
                width: (root.width - 32 - (root.across - 1) * 10) / root.across; height: 132 + name.height
                Accessible.role: Accessible.Button
                Accessible.name: modelData[1]
                Accessible.onPressAction: Backend.set("wallpaper", modelData[0])
                Wallpaper { anchors { fill: parent; bottomMargin: name.height + 6 } style: pick.modelData[0] }
                Rectangle {
                    // Rounds the picture's corners: a clip can only be square.
                    anchors { fill: parent; margins: -8; bottomMargin: name.height - 2 }
                    radius: 26; color: "transparent"
                    border { width: 8; color: root.color }
                }
                Rectangle { anchors { fill: parent; bottomMargin: name.height + 6 } visible: pick.on; radius: 18; color: "transparent"; border { width: 3; color: Theme.primary } }
                Rectangle { visible: pick.on; anchors { right: parent.right; top: parent.top; margins: 8 } width: 24; height: 24; radius: 12; color: Theme.primary; MIcon { anchors.centerIn: parent; name: "check"; size: 16; color: Theme.primaryInk } }
                Label { id: name; anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter } text: pick.modelData[1]; size: 13; strong: pick.on; color: pick.on ? Theme.primary : Theme.textDim }
                MouseArea { anchors.fill: parent; onClicked: Backend.set("wallpaper", pick.modelData[0]) }
            }
        }
    }
}

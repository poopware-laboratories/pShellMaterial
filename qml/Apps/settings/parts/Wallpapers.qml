import QtQuick
import M3
import "../../../Shell"
// The built-in wallpapers: shapes in the current colours, and pictures that bring their own.
Rectangle {
    id: root
    readonly property int across: Math.max(3, Math.floor((width - 20) / 116))
    readonly property var groups: [
        { name: "Your colours", items: [["bloom", "Bloom"], ["arches", "Arches"], ["waves", "Waves"], ["dunes", "Dunes"], ["orbit", "Orbit"], ["petals", "Petals"], ["sunrise", "Sunrise"], ["plain", "Plain"]] },
        { name: "Photos", items: [["picture:alps", "Alps"], ["picture:aurora", "Aurora"], ["picture:frozen-lake", "Frozen lake"], ["picture:sailboats", "Sailboats"], ["picture:arctic-fox", "Arctic fox"], ["picture:tetons", "Tetons"], ["picture:earthrise", "Earthrise"]] },
        { name: "Android classics", items: [["picture:architecture", "Architecture"], ["picture:canyon", "Canyon"], ["picture:chroma", "Chroma"], ["picture:flora", "Flora"], ["picture:leaf", "Leaf"], ["picture:pieces", "Pieces"]] }
    ]
    function choose(key) {
        if (key.startsWith("picture:")) Backend.useImage(Qt.resolvedUrl("../../../Wallpapers/" + key.slice(8) + ".jpg"))
        else Backend.set("wallpaper", key)
    }
    width: parent ? parent.width : 0; height: all.height + 32; radius: 4
    color: Theme.containerLow
    Column {
        id: all
        x: 16; y: 16; width: parent.width - 32; spacing: 12
        Repeater {
            model: root.groups
            Column {
                id: group
                required property var modelData
                width: all.width; spacing: 10
                Label { text: group.modelData.name; strong: true; color: Theme.textDim }
                Grid {
                    columns: root.across; columnSpacing: 10; rowSpacing: 12
                    Repeater {
                        model: group.modelData.items
                        Item {
                            id: pick
                            required property var modelData
                            readonly property bool on: Theme.cfg.wallpaper === modelData[0]
                            width: (all.width - (root.across - 1) * 10) / root.across; height: 132 + name.height
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData[1]
                            Accessible.onPressAction: root.choose(modelData[0])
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
                            MouseArea { anchors.fill: parent; onClicked: root.choose(pick.modelData[0]) }
                        }
                    }
                }
            }
        }
    }
}

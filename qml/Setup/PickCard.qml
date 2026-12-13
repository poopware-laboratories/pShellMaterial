import QtQuick
import M3
// A large choice with a picture, for a few side by side.
Pressable {
    id: root
    property string text
    property string icon
    property string picture
    property bool selected: false
    height: 124
    corner: selected ? 36 : 20; pressedCorner: 12
    color: selected ? Theme.primaryContainer : Theme.containerLow
    ink: selected ? Theme.primaryContainerInk : Theme.text
    border { width: selected ? 2 : 0; color: Theme.primary }
    Accessible.name: text
    Column {
        anchors.centerIn: parent
        spacing: 8
        Image { visible: root.picture !== ""; anchors.horizontalCenter: parent.horizontalCenter; width: 60; height: 60; source: root.picture ? "../logos/" + root.picture + ".svg" : ""; sourceSize: Qt.size(120, 120) }
        MIcon { visible: root.icon !== ""; anchors.horizontalCenter: parent.horizontalCenter; name: root.icon; size: 36; color: root.ink }
        Label { anchors.horizontalCenter: parent.horizontalCenter; text: root.text; size: 15; strong: root.selected; color: root.ink }
    }
}

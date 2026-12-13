import QtQuick
Pressable {
    id: root
    property string text
    property string icon
    property bool filled: true
    property bool tonal: false
    color: tonal ? Theme.secondaryContainer : filled ? Theme.primary : "transparent"
    ink: tonal ? Theme.secondaryContainerInk : filled ? Theme.primaryInk : Theme.primary
    pressedCorner: 10
    implicitHeight: 40
    implicitWidth: row.width + 44
    Accessible.name: text
    Row {
        id: row
        anchors.centerIn: parent
        spacing: 8
        MIcon { visible: root.icon !== ""; name: root.icon; size: 18; color: root.ink; anchors.verticalCenter: parent.verticalCenter }
        Label { text: root.text; strong: true; color: root.ink; anchors.verticalCenter: parent.verticalCenter }
    }
}

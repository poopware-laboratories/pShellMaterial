import QtQuick
Pressable {
    id: root
    property string icon
    property string title
    property string subtitle
    default property alias trailing: slot.data
    corner: 4
    color: Theme.containerLow
    implicitHeight: Math.max(60, words.height + 28)
    width: parent ? parent.width : 0
    Accessible.name: title
    MIcon { id: ic; visible: root.icon !== ""; x: 18; anchors.verticalCenter: parent.verticalCenter; name: root.icon; color: Theme.textDim }
    Column {
        id: words
        anchors { left: parent.left; leftMargin: root.icon !== "" ? 58 : 18; right: slot.left; rightMargin: 12; verticalCenter: parent.verticalCenter }
        spacing: 2
        Label { width: parent.width; text: root.title; size: 16 }
        Label { width: parent.width; text: root.subtitle; visible: text !== ""; size: 13; wrapMode: Text.Wrap; maximumLineCount: 3; color: Theme.textDim }
    }
    Row { id: slot; anchors { right: parent.right; rightMargin: 16; verticalCenter: parent.verticalCenter } }
}

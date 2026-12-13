import QtQuick
import M3
// One notification, in the shade or as a heads-up.
Rectangle {
    id: root
    property var note
    signal opened()
    signal actionTaken(string key)
    readonly property var actions: note && note.actions ? JSON.parse(note.actions) : []
    height: col.height + 28
    color: Theme.containerHigh
    Rectangle {
        x: 16; y: 16; width: 40; height: 40; radius: 20; clip: true
        color: root.note && root.note.urgency === 2 ? Theme.errorContainer : Theme.primaryContainer
        MIcon { anchors.centerIn: parent; visible: !image.visible; name: root.note ? root.note.glyph : ""; size: 22; color: root.note && root.note.urgency === 2 ? Theme.errorContainerInk : Theme.primaryContainerInk }
        Image { id: image; anchors { fill: parent; margins: 6 } visible: source != ""; source: root.note ? root.note.image : ""; sourceSize: Qt.size(96, 96); fillMode: Image.PreserveAspectFit }
    }
    MouseArea { anchors.fill: parent; onClicked: root.opened() }
    Column {
        id: col
        x: 70; y: 14; width: parent.width - 86
        spacing: 2
        Item {
            width: parent.width; height: 18
            Label { width: parent.width - 50; text: root.note ? root.note.app : ""; size: 12; color: Theme.textDim }
            Label { anchors.right: parent.right; text: root.note ? root.note.time : ""; size: 12; color: Theme.textDim }
        }
        Label { width: parent.width; text: root.note ? root.note.title : ""; textFormat: Text.PlainText; strong: true; size: 15 }
        Label { width: parent.width; visible: text !== ""; text: root.note ? root.note.body : ""; textFormat: Text.PlainText; color: Theme.textDim; wrapMode: Text.Wrap; maximumLineCount: 4 }
        Flow {
            width: parent.width; spacing: 4; visible: root.actions.length > 0
            Repeater {
                model: root.actions
                MButton { required property var modelData; height: 36; filled: false; text: modelData.label; onClicked: root.actionTaken(modelData.key) }
            }
        }
    }
}

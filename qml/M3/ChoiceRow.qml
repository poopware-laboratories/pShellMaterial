import QtQuick
// One setting with a few named values: options is [[value, label], ...].
Rectangle {
    id: root
    property string key
    property string title
    property string subtitle
    property var options: []
    width: parent ? parent.width : 0
    height: col.height + 28
    radius: 4
    color: Theme.containerLow
    Column {
        id: col
        x: 18; y: 14; width: parent.width - 36
        spacing: 10
        Label { width: parent.width; text: root.title; visible: text !== ""; size: 16 }
        Label { width: parent.width; text: root.subtitle; visible: text !== ""; size: 13; color: Theme.textDim; wrapMode: Text.Wrap }
        Flow {
            width: parent.width; spacing: 8
            Repeater {
                model: root.options
                Chip {
                    required property var modelData
                    text: modelData[1]
                    selected: Theme.cfg[root.key] === modelData[0]
                    onClicked: Backend.set(root.key, modelData[0])
                }
            }
        }
    }
}

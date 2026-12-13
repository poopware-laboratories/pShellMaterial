import QtQuick
// One-line text field.
Rectangle {
    id: root
    property alias text: input.text
    property alias input: input
    property string hint
    property int hints: 0
    property bool secret: false
    signal accepted()
    implicitHeight: 56
    width: parent ? parent.width : 200
    radius: 16
    color: Theme.containerHighest
    border { width: input.activeFocus ? 2 : 0; color: Theme.primary }
    TextInput {
        id: input
        anchors { fill: parent; leftMargin: 18; rightMargin: 18 }
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        color: Theme.text; selectionColor: Theme.primary
        echoMode: root.secret ? TextInput.Password : TextInput.Normal
        inputMethodHints: root.hints | (root.secret ? Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase : 0)
        font { family: Theme.font; pixelSize: 16 * Theme.cfg.fontScale }
        onAccepted: root.accepted()
        Label { anchors.verticalCenter: parent.verticalCenter; visible: !input.text; text: root.hint; size: 16; color: Theme.textDim }
    }
}

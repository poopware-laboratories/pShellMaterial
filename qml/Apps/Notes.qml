import QtQuick
import M3
Page {
    id: root
    property var notes: JSON.parse(Backend.load("notes") || "[]")
    property int current: -1
    onCurrentChanged: if (current < 0) { Qt.inputMethod.hide(); editor.focus = false }
    title: current < 0 ? "Notes" : ""
    canGoBack: current >= 0
    onBackRequested: finish()
    function persist() { Backend.save("notes", JSON.stringify(notes)) }
    function finish() {
        const n = notes.slice()
        if (!editor.text.trim()) n.splice(current, 1)
        current = -1; notes = n; persist()
    }
    function create() { notes = [{ text: "", at: Date.now() }].concat(notes); edit(0) }
    function edit(i) { current = i; editor.text = notes[i].text; editor.forceActiveFocus() }
    function remove() { const n = notes.slice(); n.splice(current, 1); current = -1; notes = n; persist() }
    actions: IconButton { visible: root.current >= 0; icon: "delete"; onClicked: root.remove() }

    GridView {
        id: grid
        visible: root.current < 0
        anchors { fill: parent; leftMargin: 12; rightMargin: 12 }
        cellWidth: width / 2; cellHeight: 168
        bottomMargin: 100
        model: root.notes
        delegate: Item {
            id: cell
            required property var modelData
            required property int index
            width: grid.cellWidth; height: grid.cellHeight
            Pressable {
                anchors { fill: parent; margins: 4 }
                corner: 20; color: [Theme.primaryContainer, Theme.secondaryContainer, Theme.tertiaryContainer][cell.index % 3]
                onClicked: root.edit(cell.index)
                Label {
                    anchors { fill: parent; margins: 16 }
                    text: cell.modelData.text; size: 15; wrapMode: Text.Wrap; verticalAlignment: Text.AlignTop
                    color: [Theme.primaryContainerInk, Theme.secondaryContainerInk, Theme.tertiaryContainerInk][cell.index % 3]
                }
            }
        }
    }
    Label { anchors.centerIn: parent; visible: root.current < 0 && root.notes.length === 0; text: "Tap + to write your first note"; size: 16; color: Theme.textDim }
    Flickable {
        id: flick
        visible: root.current >= 0
        anchors { fill: parent; leftMargin: 24; rightMargin: 24 }
        contentHeight: editor.height
        TextEdit {
            id: editor
            width: flick.width; height: Math.max(implicitHeight, flick.height)
            wrapMode: TextEdit.Wrap
            color: Theme.text; selectionColor: Theme.primary; selectedTextColor: Theme.primaryInk
            font { family: Theme.font; pixelSize: 18 }
            onTextChanged: if (root.current >= 0 && root.notes[root.current].text !== text) { root.notes[root.current] = { text: text, at: Date.now() }; saver.restart() }
            Label { visible: !editor.text; text: "Write something"; size: 18; color: Theme.textDim }
        }
    }
    Timer { id: saver; interval: 500; onTriggered: root.persist() }
    Component.onDestruction: if (saver.running) persist()
    Pressable {
        visible: root.current < 0
        anchors { right: parent.right; bottom: parent.bottom; margins: 20 }
        width: 72; height: 72; corner: 24; pressedCorner: 36
        color: Theme.primary; ink: Theme.primaryInk
        Accessible.name: "New note"
        onClicked: root.create()
        MIcon { anchors.centerIn: parent; name: "add"; size: 32; color: Theme.primaryInk }
    }
}

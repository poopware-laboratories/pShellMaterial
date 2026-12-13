import QtQuick
import M3
import "../Shell"
Page {
    id: root
    property string tab: "keypad"
    property string number: ""
    property var editing: null              // {id, name, number} while adding or changing a contact
    property string problem: ""
    title: editing ? (editing.id ? "Edit contact" : "New contact") : "Phone"
    canGoBack: !!editing
    onBackRequested: editing = null
    Connections { target: Tel; function onFailed(why) { root.problem = why || "The call didn't start" } }
    function dial(n) { problem = ""; Tel.dial(n) }

    Row {
        id: tabs
        visible: !root.editing
        x: 16; spacing: 8; height: 48
        Repeater {
            model: [["keypad", "Keypad"], ["recents", "Recents"], ["contacts", "Contacts"]]
            Chip { required property var modelData; text: modelData[1]; selected: root.tab === modelData[0]; onClicked: root.tab = modelData[0] }
        }
    }
    Label { id: problemLine; visible: root.problem !== ""; anchors { top: tabs.bottom; topMargin: 4; horizontalCenter: parent.horizontalCenter } text: root.problem; color: Theme.error }

    // --- keypad
    Item {
        visible: root.tab === "keypad" && !root.editing
        anchors { fill: parent; topMargin: 60 }
        Column {
            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 20 }
            spacing: 16
            Label { anchors.horizontalCenter: parent.horizontalCenter; text: Tel.nameOf(root.number) || " "; color: Theme.textDim }
            Label { anchors.horizontalCenter: parent.horizontalCenter; width: Math.min(implicitWidth, 340); elide: Text.ElideLeft; text: root.number || " "; size: 36 }
            KeyPad { dialer: true; keyHeight: 66; keyWidth: 92; onKey: k => root.number += k; onHeld: k => { if (k === "0") root.number += "+" } }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 12
                IconButton { width: 92; height: 66; icon: "person_add"; opacity: root.number ? 1 : 0; onClicked: if (root.number) root.editing = { id: 0, name: "", number: root.number } }
                Pressable { width: 92; height: 66; pressedCorner: 20; color: "#188038"; ink: "white"; available: root.number !== ""; Accessible.name: "Call"; onClicked: root.dial(root.number); MIcon { anchors.centerIn: parent; name: "call"; size: 30; color: "white" } }
                IconButton { width: 92; height: 66; icon: "backspace"; opacity: root.number ? 1 : 0; onClicked: root.number = root.number.slice(0, -1); onHeld: root.number = "" }
            }
        }
    }
    // --- recents and contacts
    component People: ListView {
        anchors { fill: parent; topMargin: 60; leftMargin: 16; rightMargin: 16 }
        clip: true; spacing: 2
    }
    People {
        visible: root.tab === "recents" && !root.editing
        model: Tel.calls
        delegate: ListRow {
            required property var modelData
            width: ListView.view.width
            icon: ({ out: "call_made", in: "call_received", missed: "call_missed", declined: "call_end" })[modelData.kind]
            title: modelData.name || modelData.number || "Unknown number"
            subtitle: new Date(modelData.time * 1000).toLocaleString(Qt.locale(), "ddd d MMM, " + (Theme.cfg.clock24 ? "HH:mm" : "h:mm ap")) + ({ missed: " · Missed", declined: " · Declined" }[modelData.kind] || "")
            onClicked: root.dial(modelData.number)
        }
        Label { anchors.centerIn: parent; visible: parent.count === 0; text: "No calls yet"; color: Theme.textDim }
    }
    People {
        visible: root.tab === "contacts" && !root.editing
        model: Tel.contacts
        delegate: ListRow {
            id: person
            required property var modelData
            width: ListView.view.width
            icon: "person"; title: modelData.name; subtitle: modelData.number
            onClicked: root.editing = modelData
            IconButton { icon: "call"; ink: Theme.primary; onClicked: root.dial(person.modelData.number) }
        }
        footer: Item { width: parent ? parent.width : 0; height: 72; MButton { anchors.centerIn: parent; tonal: true; icon: "person_add"; text: "New contact"; onClicked: root.editing = { id: 0, name: "", number: "" } } }
    }
    // --- edit
    Column {
        visible: !!root.editing
        x: 16; width: parent.width - 32; spacing: 12
        TextBox { id: name; hint: "Name"; text: root.editing ? root.editing.name : "" }
        TextBox { id: num; hint: "Number"; hints: Qt.ImhDialableCharactersOnly; text: root.editing ? root.editing.number : "" }
        Row {
            spacing: 8
            MButton { text: "Save"; available: name.text.trim() !== "" && num.text.trim() !== ""; onClicked: { Tel.saveContact(root.editing.id, name.text, num.text); root.editing = null; root.tab = "contacts" } }
            MButton { visible: !!root.editing && root.editing.id > 0; filled: false; text: "Delete"; onClicked: { Tel.removeContact(root.editing.id); root.editing = null } }
        }
    }
}

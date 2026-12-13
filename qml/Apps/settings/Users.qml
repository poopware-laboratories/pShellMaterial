import QtQuick
import M3
SettingsPage {
    id: root
    property string mode: ""              // "", "add" or the name of a user being removed
    property string note: ""
    Connections { target: Lock; function onUsersSaved(error) { root.note = error || "Done"; if (!error) root.mode = ""; mine.text = "" } }
    Section {
        title: "People on this device"
        Repeater {
            model: Lock.users
            ListRow {
                id: row
                required property var modelData
                icon: "person"; title: modelData.full; subtitle: modelData.me ? "You" : modelData.name
                IconButton { visible: !row.modelData.me; icon: "delete"; onClicked: { root.note = ""; root.mode = row.modelData.name } }
            }
        }
        ListRow { icon: "person_add"; title: "Add a user"; onClicked: { root.note = ""; root.mode = "add" } }
    }
    Column {
        visible: root.mode !== ""
        width: parent.width; spacing: 10
        Label { x: 18; width: parent.width - 36; wrapMode: Text.Wrap; text: root.mode === "add" ? "New user" : "Remove " + root.mode + "? This deletes their files for good."; color: root.mode === "add" ? Theme.text : Theme.error }
        TextBox { id: full; visible: root.mode === "add"; hint: "Name" }
        TextBox { id: login; visible: root.mode === "add"; hint: "Login name"; hints: Qt.ImhLowercaseOnly | Qt.ImhNoPredictiveText; text: full.text.toLowerCase().normalize("NFD").replace(/[^a-z0-9]/g, "") }
        TextBox { id: pass; visible: root.mode === "add"; hint: "Their password"; secret: true }
        TextBox { id: mine; hint: "Your own password"; secret: true }
        Row {
            spacing: 8
            MButton { text: root.mode === "add" ? "Add" : "Delete user and files"; available: mine.text !== "" && (root.mode !== "add" || login.text !== "" && pass.text !== ""); onClicked: root.mode === "add" ? Lock.addUser(mine.text, login.text, full.text, pass.text) : Lock.removeUser(mine.text, root.mode) }
            MButton { filled: false; text: "Cancel"; onClicked: root.mode = "" }
        }
    }
    Label { x: 18; width: parent.width - 36; wrapMode: Text.Wrap; visible: root.note !== ""; text: root.note; color: Theme.primary }
    Label { x: 18; width: parent.width - 36; wrapMode: Text.Wrap; size: 13; color: Theme.textDim; text: "Each person has their own apps, files, colours and lock. To switch, hold the power button and choose Switch user. That closes your apps." }
}

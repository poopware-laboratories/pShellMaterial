import QtQuick
import M3
Page {
    id: root
    property string number: ""             // the open conversation
    property bool fresh: false
    readonly property string who: Tel.nameOf(number) || number
    title: fresh ? "New message" : number ? who : "Messages"
    canGoBack: number !== "" || fresh
    onBackRequested: { number = ""; fresh = false }
    function show(n) { fresh = false; number = n; reload(); Tel.markRead(n) }
    function reload() { talk.model = number ? Tel.thread(number) : []; Qt.callLater(talk.positionViewAtEnd) }
    function when(t) { const d = new Date(t * 1000); return d.toDateString() === new Date().toDateString() ? Theme.time(d) : d.toLocaleDateString(Qt.locale(), "d MMM") }
    Connections { target: Tel; function onChanged() { if (root.number) { root.reload(); Tel.markRead(root.number) } } }

    ListView {
        visible: !root.number && !root.fresh
        anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
        clip: true; spacing: 2
        model: Tel.threads
        delegate: ListRow {
            id: row
            required property var modelData
            width: ListView.view.width
            icon: "person"; title: modelData.name || modelData.number
            subtitle: (modelData.sent ? "You: " : "") + modelData.body.replace(/\s+/g, " ").slice(0, 90)
            onClicked: root.show(modelData.number)
            Column {
                Label { anchors.right: parent.right; text: root.when(row.modelData.time); size: 12; color: Theme.textDim }
                Rectangle { anchors.right: parent.right; visible: row.modelData.unread > 0; width: Math.max(20, n.width + 10); height: 20; radius: 10; color: Theme.primary; Label { id: n; anchors.centerIn: parent; text: row.modelData.unread; size: 11; strong: true; color: Theme.primaryInk } }
            }
        }
        Label { anchors.centerIn: parent; visible: parent.count === 0; text: "No messages yet"; color: Theme.textDim }
    }
    Pressable {
        visible: !root.number && !root.fresh
        anchors { right: parent.right; bottom: parent.bottom; margins: 24 }
        width: 72; height: 72; corner: 24; pressedCorner: 36
        color: Theme.primary; ink: Theme.primaryInk
        Accessible.name: "New message"
        onClicked: root.fresh = true
        MIcon { anchors.centerIn: parent; name: "chat"; size: 28; color: Theme.primaryInk }
    }
    Column {
        visible: root.fresh
        x: 16; width: parent.width - 32; spacing: 8
        TextBox { id: to; hint: "Name or number"; onAccepted: if (/\d{3}/.test(text)) root.show(text) }
        Section {
            Repeater {
                model: Tel.contacts.filter(c => (c.name + c.number).toLowerCase().includes(to.text.trim().toLowerCase())).slice(0, 8)
                ListRow { required property var modelData; icon: "person"; title: modelData.name; subtitle: modelData.number; onClicked: root.show(modelData.number) }
            }
        }
        MButton { visible: /\d{3}/.test(to.text); text: "Write to " + to.text; onClicked: root.show(to.text) }
    }
    ListView {
        id: talk
        visible: root.number !== ""
        anchors { top: parent.top; left: parent.left; right: parent.right; bottom: compose.top; margins: 16; bottomMargin: 8 }
        clip: true; spacing: 4
        onHeightChanged: positionViewAtEnd()
        delegate: Item {
            id: msg
            required property var modelData
            width: ListView.view.width; height: bubble.height + state.height
            Rectangle {
                id: bubble
                x: msg.modelData.sent ? parent.width - width : 0
                width: Math.min(words.implicitWidth + 32, parent.width * 0.8); height: words.height + 22
                radius: 22
                bottomRightRadius: msg.modelData.sent ? 6 : 22; bottomLeftRadius: msg.modelData.sent ? 22 : 6
                color: msg.modelData.sent ? Theme.primary : Theme.containerHighest
                // PlainText: a message must never be read as markup.
                Text { id: words; x: 16; y: 11; width: Math.min(implicitWidth, msg.width * 0.8 - 32); text: msg.modelData.body; textFormat: Text.PlainText; wrapMode: Text.Wrap; color: msg.modelData.sent ? Theme.primaryInk : Theme.text; font { family: Theme.font; pixelSize: 16 * Theme.cfg.fontScale } }
            }
            Label { id: state; anchors { top: bubble.bottom; topMargin: 2 } x: msg.modelData.sent ? parent.width - width - 8 : 8; height: 18; size: 11; color: msg.modelData.state === "failed" ? Theme.error : Theme.textDim; text: msg.modelData.state === "failed" ? "Not sent" : msg.modelData.state === "sending" ? "Sending" : root.when(msg.modelData.time) }
        }
    }
    Row {
        id: compose
        visible: root.number !== ""
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 12 }
        spacing: 8
        Rectangle {
            width: parent.width - 64; height: Math.min(140, Math.max(56, box.contentHeight + 32)); radius: 28
            color: Theme.containerHighest
            Flickable {
                anchors { fill: parent; leftMargin: 22; rightMargin: 16; topMargin: 4; bottomMargin: 4 }
                clip: true; contentHeight: box.height
                TextEdit {
                    id: box
                    width: parent.width; height: Math.max(48, contentHeight + 24); topPadding: 12
                    wrapMode: TextEdit.Wrap; textFormat: TextEdit.PlainText
                    color: Theme.text; selectionColor: Theme.primary
                    font { family: Theme.font; pixelSize: 16 * Theme.cfg.fontScale }
                    Label { y: 12; visible: !box.text; text: "Text message"; size: 16; color: Theme.textDim }
                }
            }
        }
        Pressable {
            anchors.bottom: parent.bottom
            width: 56; height: 56; pressedCorner: 16
            color: Theme.primary; ink: Theme.primaryInk; available: box.text.trim() !== ""
            Accessible.name: "Send"
            onClicked: { Tel.send(root.number, box.text.trim()); box.text = "" }
            MIcon { anchors.centerIn: parent; name: "send"; color: Theme.primaryInk }
        }
    }
}

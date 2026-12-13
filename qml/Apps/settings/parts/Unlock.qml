import QtQuick
import M3
// Choosing swipe, PIN or password. Changing a lock always asks for the current one first.
Column {
    id: root
    width: parent ? parent.width : 0
    spacing: 24
    property string want: ""              // the method being switched to, while asking
    property string step: ""              // current | new | again
    property string current: ""
    property string fresh: ""
    property string note: ""
    onStepChanged: if (step !== "") box.input.forceActiveFocus()
    function begin(m) { note = ""; want = m; current = ""; fresh = ""; box.text = ""; step = Lock.secure ? "current" : m === "swipe" ? "" : "new"; if (!step) finish() }
    function finish() { Lock.change(current, want, want === "pin" ? fresh : want === "password" && !Lock.secure ? fresh : want === "password" ? fresh : ""); step = "" }
    function cancel() { step = ""; current = fresh = box.text = "" }
    function next() {
        const t = box.text
        box.text = ""; note = ""
        if (step === "current") { current = t; if (want === "swipe") finish(); else step = "new" }
        else if (step === "new") {
            if (want === "password") { fresh = t; if (Lock.method !== "pin") current = current || t; finish() }
            else if (!/^\d{4,16}$/.test(t)) note = "Use 4 to 16 digits"
            else { fresh = t; step = "again" }
        } else if (t !== fresh) { note = "The two PINs differ"; step = "new" }
        else finish()
    }
    Connections {
        target: Lock
        function onSaved(error) { root.note = error || (Lock.secure ? "Your lock is on" : "The lock is off"); root.current = root.fresh = "" }
    }
    Section {
        title: "Unlock with"
        Repeater {
            model: [["swipe", "Swipe", "No protection"], ["pin", "PIN", "4 to 16 digits, only for this screen"], ["password", "Password", "Your account password"]]
            ListRow { required property var modelData; title: modelData[1]; subtitle: modelData[2]; onClicked: root.begin(modelData[0]); MIcon { visible: Lock.method === modelData[0]; name: "check"; color: Theme.primary } }
        }
    }
    Column {
        visible: root.step !== ""
        width: parent.width; spacing: 10
        Label { x: 18; text: root.step === "current" ? (Lock.method === "pin" ? "Current PIN" : "Your password") : root.step === "again" ? "Type the new PIN again" : root.want === "pin" ? "New PIN" : "Your account password" }
        TextBox { id: box; secret: true; hints: root.step === "current" ? (Lock.method === "pin" ? Qt.ImhDigitsOnly : 0) : root.want === "pin" ? Qt.ImhDigitsOnly : 0; onAccepted: root.next() }
        Row { spacing: 8; MButton { text: "Next"; available: box.text !== ""; onClicked: root.next() } MButton { filled: false; text: "Cancel"; onClicked: root.cancel() } }
    }
    Label { x: 18; visible: root.note !== ""; width: parent.width - 36; wrapMode: Text.Wrap; text: root.note; color: Theme.primary }
}

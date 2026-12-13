import QtQuick
import M3
import "../../Shell"
SettingsPage {
    id: root
    property string want: ""              // the method being switched to, while asking
    property string step: ""              // current | new | again
    property string current: ""
    property string fresh: ""
    property string note: ""
    property real progress: -1
    function begin(m) { note = ""; want = m; current = ""; fresh = ""; box.text = ""; step = Lock.secure ? "current" : m === "swipe" ? "" : "new"; if (!step) finish() }
    function finish() { Lock.change(current, want, want === "pin" ? fresh : want === "password" && !Lock.secure ? fresh : want === "password" ? fresh : ""); step = "" }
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
        function onEnrolled(p, done, hint) { root.progress = done ? -1 : p; root.note = p === 1 ? "Fingerprint added" : hint }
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
        Row { spacing: 8; MButton { text: "Next"; available: box.text !== ""; onClicked: root.next() } MButton { filled: false; text: "Cancel"; onClicked: root.step = "" } }
    }
    Label { x: 18; visible: root.note !== ""; text: root.note; color: Theme.primary }
    Section {
        title: "Fingerprint"
        ListRow {
            icon: "fingerprint"
            available: Lock.hasReader && Lock.secure
            title: root.progress >= 0 ? "Touch the sensor, lift, and touch again" : "Add a fingerprint"
            subtitle: !Lock.hasReader ? "No fingerprint reader found" : !Lock.secure ? "Set a PIN or password first" : Lock.fingers === 0 ? "None added" : Lock.fingers === 1 ? "1 added" : Lock.fingers + " added"
            onClicked: if (root.progress < 0) { root.progress = 0; root.note = ""; Lock.enroll(["right-index-finger", "left-index-finger", "right-thumb", "left-thumb", "right-middle-finger"][Math.min(4, Lock.fingers)]) }
        }
        Rectangle {
            visible: root.progress >= 0
            width: parent.width; height: 40; color: Theme.containerLow
            Rectangle { x: 18; width: parent.width - 36; height: 8; radius: 4; anchors.verticalCenter: parent.verticalCenter; color: Theme.secondaryContainer
                Rectangle { width: parent.width * Math.max(0, root.progress); height: 8; radius: 4; color: Theme.primary; Behavior on width { NumberAnimation { duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springy } } } }
        }
        ListRow { visible: Lock.fingers > 0; icon: "delete"; title: "Remove all fingerprints"; onClicked: Lock.forgetFingers() }
        ToggleRow { key: "fpSpot"; icon: "smartphone"; title: "The sensor is under the screen"; subtitle: "Shows a bright spot where to touch" }
        SliderRow { visible: Theme.cfg.fpSpot; key: "fpSpotY"; title: "Height of the spot"; from: 0.5; to: 0.95; step: 0.005; live: true; format: v => Math.round(v * 100) + "%" }
    }
    Section {
        title: "Lock screen"
        ToggleRow { key: "lockOnStart"; icon: "lock"; title: "Show it even without a PIN"; subtitle: "When the shell starts and the screen turns off" }
        ToggleRow { key: "lockNotes"; icon: "notifications"; title: "Show what notifications say"; subtitle: "Off only says which app sent one" }
    }
    Label { x: 18; width: parent.width - 36; wrapMode: Text.Wrap; size: 13; color: Theme.textDim; text: "After a restart, and after five unknown fingers, the PIN or password is needed. Five wrong tries start a wait that doubles each time." }
}

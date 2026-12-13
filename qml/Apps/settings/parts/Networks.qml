import QtQuick
import M3
// Wi-Fi networks in range, and joining one.
Column {
    id: root
    property var asking: null                  // the network whose password is being typed
    property string note: ""
    readonly property bool online: Backend.wifi.ssid !== "" || Nets.list.some(n => n.active)
    width: parent ? parent.width : 0
    spacing: 12
    function pick(n) {
        note = ""
        if (n.active || Nets.joining) return
        if (n.known || n.kind === "open") Nets.join(n.ssid, ""); else ask(n)
    }
    function ask(n) { box.text = ""; asking = n; box.input.forceActiveFocus() }
    function join() { if (!go.available) return; const n = asking, secret = box.text; back(); Nets.join(n.ssid, secret) }
    function back() { if (!asking) return false; Qt.inputMethod.hide(); box.input.focus = false; box.text = ""; asking = null; return true }
    Component.onCompleted: Nets.watch(true)
    Component.onDestruction: Nets.watch(false)
    Connections {
        target: Nets
        function onJoined(ssid, error) {
            root.note = error
            const n = Nets.list.find(x => x.ssid === ssid)
            if (error && n && n.kind !== "open" && !root.asking) root.ask(n)
        }
    }
    Section {
        visible: !root.asking
        ListRow {
            icon: "wifi"; title: "Wi-Fi"; subtitle: Backend.toggles.wifi.on ? "" : "Off"
            onClicked: Backend.setToggle("wifi", !Backend.toggles.wifi.on)
            MSwitch { checked: Backend.toggles.wifi.on; onToggled: on => Backend.setToggle("wifi", on) }
        }
        Repeater {
            model: Backend.toggles.wifi.on ? Nets.list : []
            ListRow {
                required property var modelData
                readonly property bool joining: Nets.joining === modelData.ssid
                available: modelData.kind !== "other" || modelData.known || modelData.active
                title: modelData.ssid
                subtitle: joining ? "Connecting…" : modelData.active ? "Connected" : modelData.known ? "Saved" : modelData.kind === "open" ? "Open: others nearby can read what you send" : modelData.kind === "other" ? "This kind of network can't be joined here" : ""
                color: modelData.active ? Theme.secondaryContainer : Theme.containerLow
                onClicked: root.pick(modelData)
                Row {
                    spacing: 10
                    MIcon { visible: parent.parent.parent.modelData.kind !== "open"; name: "lock"; size: 18; color: Theme.textDim; anchors.verticalCenter: parent.verticalCenter }
                    Row {
                        // Four bars, the missing ones faint.
                        spacing: 2; anchors.verticalCenter: parent.verticalCenter
                        readonly property int bars: parent.parent.parent.modelData.bars
                        Repeater { model: 4; Rectangle { required property int index; width: 4; height: 6 + index * 4; radius: 2; anchors.bottom: parent.bottom; color: Theme.textDim; opacity: index < parent.bars ? 1 : 0.25 } }
                    }
                }
            }
        }
    }
    Label { x: 18; visible: !root.asking && Backend.toggles.wifi.on && Nets.list.length === 0; text: "Looking for networks"; color: Theme.textDim }
    Column {
        visible: !!root.asking
        width: parent.width; spacing: 12
        Label { x: 18; width: parent.width - 36; text: root.asking ? root.asking.ssid : ""; size: 18; strong: true }
        TextBox { id: box; secret: !show.checked; hints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase; hint: "Password"; onAccepted: root.join() }
        ListRow { corner: 20; title: "Show password"; onClicked: show.checked = !show.checked; MSwitch { id: show; onToggled: on => checked = on } }
        Row {
            spacing: 8
            MButton { id: go; text: "Connect"; available: box.text.length >= (root.asking && root.asking.kind === "sae" ? 1 : 8) && box.text.length <= 64; onClicked: root.join() }
            MButton { filled: false; text: "Cancel"; onClicked: root.back() }
        }
    }
    Label { x: 18; width: parent.width - 36; visible: root.note !== ""; text: root.note; wrapMode: Text.Wrap; color: Theme.error }
}

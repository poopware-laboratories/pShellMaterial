import QtQuick
import M3
// The current call. Shows over the lock screen, so calls can be answered without unlocking.
Rectangle {
    id: root
    required property var shell
    property bool minimised: false
    property bool keypad: false
    property string typed: ""
    readonly property var call: Tel.call
    readonly property bool live: !!call.state && call.state !== "ended"
    readonly property string who: call.name || call.number || "Unknown number"
    readonly property string length: {
        if (call.state !== "active") return ({ incoming: "Incoming call", ringing: "Ringing", dialing: "Calling", held: "On hold", ended: "Call ended" })[call.state] || ""
        const s = Math.max(0, Math.floor(shell.now / 1000) - call.answered)
        return (s >= 3600 ? Math.floor(s / 3600) + ":" : "") + String(Math.floor(s / 60) % 60).padStart(s >= 3600 ? 2 : 1, "0") + ":" + String(s % 60).padStart(2, "0")
    }
    property bool ringing: live && call.state === "incoming"
    anchors.fill: parent
    color: Theme.mix(Theme.surface, Theme.primaryContainer, 0.5)
    visible: opacity > 0
    opacity: (live || linger.running) && !minimised ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: Theme.medium } }
    onRingingChanged: if (ringing) { minimised = false; shell.closePowerMenu(); Power.setScreen(true); Power.feedback("phone-incoming-call") } else Power.endFeedback("phone-incoming-call")
    onLiveChanged: { if (live) { minimised = false; keypad = false; typed = "" } else linger.start() }
    Timer { id: linger; interval: 1200 }
    MouseArea { anchors.fill: parent }

    Column {
        y: root.shell.barHeight + 60
        anchors.horizontalCenter: parent.horizontalCenter
        width: parent.width - 48
        spacing: 10
        Cookie {
            id: face
            width: 148; height: 148; anchors.horizontalCenter: parent.horizontalCenter
            lobes: 9; color: Theme.primary
            visible: !root.keypad
            NumberAnimation on rotation { running: root.ringing && Theme.fx; from: 0; to: 360; duration: 12000; loops: Animation.Infinite }
            MIcon { anchors.centerIn: parent; rotation: -face.rotation; name: "person"; size: 72; color: Theme.primaryInk }
        }
        Label { anchors.horizontalCenter: parent.horizontalCenter; width: Math.min(implicitWidth, parent.width); text: root.who; size: 32 }
        Label { anchors.horizontalCenter: parent.horizontalCenter; visible: !!root.call.name; text: root.call.number || ""; color: Theme.textDim }
        Label { anchors.horizontalCenter: parent.horizontalCenter; text: root.length; size: 18; color: Theme.textDim }
        Label { anchors.horizontalCenter: parent.horizontalCenter; visible: root.keypad; text: root.typed; size: 24 }
    }
    KeyPad {
        anchors { horizontalCenter: parent.horizontalCenter; bottom: buttons.top; bottomMargin: 28 }
        visible: root.keypad
        dialer: true; keyHeight: 64
        onKey: k => { root.typed += k; Tel.tone(k) }
    }
    Row {
        id: buttons
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 80 }
        spacing: root.ringing ? 72 : 20
        component Round: Pressable { property string icon; property string label; width: 84; height: 84; corner: 42; pressedCorner: 24; Accessible.name: label; MIcon { anchors.centerIn: parent; name: parent.icon; size: 34; color: parent.ink } }
        Round { visible: root.call.state === "active"; icon: "dialpad"; label: "Keypad"; color: root.keypad ? Theme.primary : Theme.secondaryContainer; ink: root.keypad ? Theme.primaryInk : Theme.secondaryContainerInk; onClicked: root.keypad = !root.keypad }
        Round { icon: "call_end"; label: "Hang up"; color: "#b3261e"; ink: "white"; onClicked: Tel.hangUp() }
        Round { visible: root.ringing; icon: "call"; label: "Answer"; color: "#188038"; ink: "white"; onClicked: Tel.answer() }
        Round { visible: !root.ringing && !root.shell.locked; icon: "expand_more"; label: "Back to the phone"; color: Theme.secondaryContainer; ink: Theme.secondaryContainerInk; onClicked: root.minimised = true }
    }
}

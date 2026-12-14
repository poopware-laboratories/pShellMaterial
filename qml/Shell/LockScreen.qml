import QtQuick
import QtQuick.Effects
import M3
// Clock and notifications; swipe up to open, or to the PIN or password when one is set.
Item {
    id: root
    required property var shell
    property bool locked: true
    property bool asking: false        // the PIN or password page is up
    property bool typePassword: Lock.method === "password"
    property string pin: ""
    property bool wrong: false
    property string hint: ""
    readonly property bool covering: locked && y === 0
    width: parent.width; height: parent.height
    visible: y > -height
    Behavior on y { enabled: !drag.active; NumberAnimation { duration: Theme.slow; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.emphasized } }

    function lock() { if (!locked) { locked = true; y = 0 } reset(); forceActiveFocus(); Lock.startFinger() }
    function unlock() { locked = false; y = Qt.binding(() => -height); reset(); Lock.stopFinger(); shell.unlocked() }
    function reset() { asking = false; pin = ""; wrong = false; hint = ""; field.text = ""; typePassword = Qt.binding(() => Lock.method === "password") }
    function ask() { if (!Lock.secure) unlock(); else asking = true }
    function type(k) { if (wrong) { pin = ""; wrong = false } if (pin.length < 16) pin += k }
    function submit() { if (typePassword ? field.text : pin) Lock.verify(typePassword ? field.text : pin, typePassword) }
    onAskingChanged: if (asking && typePassword) field.forceActiveFocus(); else if (locked) forceActiveFocus()
    onTypePasswordChanged: if (asking && typePassword) field.forceActiveFocus()

    Connections {
        target: Lock
        function onVerified(ok) {
            if (!root.locked) return
            if (ok) return root.unlock()
            root.wrong = true; root.hint = "That is not right"; field.text = ""
            Power.feedback("message-missed-notification")
        }
        function onFinger(result, hint) {
            if (!root.locked) return
            if (result === "match") { Power.setScreen(true); return root.unlock() }
            root.hint = hint
            if (result !== "off") Qt.callLater(Lock.startFinger)
        }
    }
    Keys.onPressed: e => {
        if (!asking || typePassword) { if (e.text.trim()) { ask(); if (Lock.secure && !typePassword && /\d/.test(e.text)) type(e.text) } }
        else if (/^\d$/.test(e.text)) type(e.text)
        else if (e.key === Qt.Key_Backspace) pin = pin.slice(0, -1)
        else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) submit()
        else if (e.key === Qt.Key_Escape) asking = false
        e.accepted = true
    }

    Wallpaper {
        anchors.fill: parent
        shaded: true
        layer.enabled: Theme.fx && page.opacity > 0
        layer.effect: MultiEffect { blurEnabled: true; blurMax: 64; blur: page.opacity; autoPaddingEnabled: false }
    }
    MouseArea { anchors.fill: parent }
    DragHandler {
        id: drag
        target: Lock.secure ? null : root
        xAxis.enabled: false
        yAxis.maximum: 0
        property real moved: 0             // activeTranslation is already back at 0 on release
        onActiveTranslationChanged: if (active) moved = activeTranslation.y
        onActiveChanged: {
            if (active) return
            if (Lock.secure) { if (moved < -60) root.ask(); else if (moved > 60) root.asking = false }
            else if (root.y < -root.height * 0.15) root.unlock()
            else root.y = 0
        }
    }

    // --- cover
    Item {
        anchors.fill: parent
        opacity: root.asking ? 0 : 1
        visible: opacity > 0
        scale: root.asking ? 0.94 : 1
        Behavior on opacity { NumberAnimation { duration: Theme.fast } }
        Behavior on scale { NumberAnimation { duration: Theme.medium } }
        Column {
            id: clock
            y: parent.height * (cards.visible ? 0.08 : 0.12)
            anchors.horizontalCenter: parent.horizontalCenter
            readonly property int digits: cards.visible ? 104 : 156
            Label { anchors.horizontalCenter: parent.horizontalCenter; text: root.shell.now.toLocaleDateString(Qt.locale(), "ddd, d MMM"); size: 18; color: Theme.wallInk }
            Label { anchors.horizontalCenter: parent.horizontalCenter; text: Theme.time(root.shell.now).split(":")[0].padStart(2, "0"); size: clock.digits; lineHeight: 0.82; font.weight: Font.DemiBold; color: Theme.onPicture ? Theme.wallInk : Theme.primary }
            Label { anchors.horizontalCenter: parent.horizontalCenter; text: Theme.time(root.shell.now).split(":")[1]; size: clock.digits; lineHeight: 0.82; font.weight: Font.DemiBold; color: Theme.onPicture ? Theme.wallInk : Theme.tertiary }
        }
        Column {
            id: cards
            visible: root.shell.notifications.count > 0
            anchors { top: clock.bottom; topMargin: 20; left: parent.left; right: parent.right; margins: 16 }
            spacing: 4
            Repeater {
                model: root.shell.notifications
                NoteCard {
                    required property int index
                    required property var model
                    visible: index < 3
                    readonly property bool hide: Lock.secure && !Theme.cfg.lockNotes
                    note: hide ? { app: model.app, title: "New notification", body: "", glyph: model.glyph, image: "", time: model.time, actions: "[]" } : Object.assign({ actions: "[]" }, { app: model.app, title: model.title, body: model.body, glyph: model.glyph, image: model.image, time: model.time })
                    width: cards.width; radius: 24
                    onOpened: root.shell.whenUnlocked(() => root.shell.openNote({ nid: model.nid, appId: model.appId, openable: model.openable }))
                }
            }
        }
        Label { anchors { bottom: parent.bottom; bottomMargin: 72; horizontalCenter: parent.horizontalCenter } text: root.hint; strong: true; color: Theme.error }
        Row {
            anchors { bottom: parent.bottom; bottomMargin: 40; horizontalCenter: parent.horizontalCenter }
            spacing: 8
            MIcon { visible: Lock.secure; size: 18; name: Lock.fingerReady ? "fingerprint" : "lock"; color: Theme.onPicture ? Theme.wallInk : Theme.textDim; anchors.verticalCenter: parent.verticalCenter }
            Label { text: Lock.fingerReady ? "Touch the sensor or swipe up" : "Swipe up to open"; size: 15; color: Theme.onPicture ? Theme.wallInk : Theme.textDim }
        }
        Cookie {
            // Shows where an in-display reader is; some need this light to see the finger.
            visible: Lock.fingerReady && Theme.cfg.fpSpot
            width: 84; height: 84; x: (parent.width - width) / 2; y: parent.height * Theme.cfg.fpSpotY - height / 2
            color: Theme.primaryContainer
            MIcon { anchors.centerIn: parent; name: "fingerprint"; size: 44; color: Theme.primaryContainerInk }
        }
    }

    // --- PIN or password
    Item {
        id: page
        anchors.fill: parent
        opacity: root.asking ? 1 : 0
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: Theme.fast } }
        Rectangle { anchors.fill: parent; color: Theme.surface; opacity: Theme.fx ? 0.55 : 0.94 }
        Column {
            anchors.horizontalCenter: parent.horizontalCenter
            y: Math.max(root.shell.barHeight + 20, parent.height * (root.typePassword ? 0.16 : 0.14))
            spacing: 22
            width: parent.width - 48
            MIcon { anchors.horizontalCenter: parent.horizontalCenter; name: "lock"; size: 28; color: Theme.primary }
            Label { anchors.horizontalCenter: parent.horizontalCenter; text: Lock.wait > 0 ? "Try again in " + (Lock.wait > 90 ? Math.ceil(Lock.wait / 60) + " minutes" : Lock.wait + " seconds") : root.hint || (root.typePassword ? "Enter your password" : "Enter your PIN"); size: 20; color: root.wrong ? Theme.error : Theme.text }
            PinShapes { anchors.horizontalCenter: parent.horizontalCenter; visible: !root.typePassword; count: root.pin.length; wrong: root.wrong }
            Rectangle {
                visible: root.typePassword
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(340, parent.width); height: 56; radius: 28
                color: Theme.containerHighest
                border { width: field.activeFocus ? 2 : 0; color: Theme.primary }
                TextInput {
                    id: field
                    anchors { fill: parent; leftMargin: 24; rightMargin: 24 }
                    verticalAlignment: TextInput.AlignVCenter
                    echoMode: TextInput.Password
                    inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase
                    enabled: root.locked && Lock.wait === 0
                    clip: true
                    color: Theme.text; selectionColor: Theme.primary
                    font { family: Theme.font; pixelSize: 18 }
                    onTextEdited: { root.wrong = false; root.hint = "" }
                    onAccepted: root.submit()
                }
            }
            KeyPad {
                visible: !root.typePassword
                anchors.horizontalCenter: parent.horizontalCenter
                ready: Lock.wait === 0
                onKey: k => { root.hint = ""; root.type(k); Power.feedback("button-pressed") }
                onErase: root.pin = root.pin.slice(0, -1)
            }
            MButton { anchors.horizontalCenter: parent.horizontalCenter; width: 160; height: 52; text: "Unlock"; available: Lock.wait === 0 && (root.typePassword ? field.text !== "" : root.pin.length > 3); onClicked: root.submit() }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                MButton { filled: false; visible: Lock.method === "pin"; text: root.typePassword ? "Use PIN" : "Use password"; onClicked: { root.hint = ""; root.wrong = false; root.typePassword = !root.typePassword } }
                MButton { filled: false; text: "Cancel"; onClicked: root.asking = false }
            }
        }
    }
}

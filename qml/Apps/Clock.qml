import QtQuick
import M3
import "../Shell"
Page {
    id: root
    title: ["Clock", "Timer", "Stopwatch"][tab]
    property int tab: 0
    property date now: new Date()
    Timer { interval: 100; repeat: true; running: true; onTriggered: { root.now = new Date(); if (root.timerEnd && root.now >= root.timerEnd) root.finish() } }
    // Timer
    property int picked: 300
    property real timerEnd: 0
    property real timerLeft: 0
    readonly property real remaining: timerEnd ? Math.max(0, timerEnd - now) : timerLeft
    property bool rang: false
    Component.onDestruction: if (timerEnd) Backend.setActivity("timer", {})      // the timer ends with the app
    function tellIsland() { Backend.setActivity("timer", timerEnd ? { end: timerEnd } : {}) }
    function finish() { timerEnd = 0; tellIsland(); timerLeft = 0; rang = true; Backend.notify("clock", "Timer finished", clock(picked * 1000)) }
    function clock(ms) { const s = Math.ceil(ms / 1000), p = n => String(n).padStart(2, "0"); return (s >= 3600 ? Math.floor(s / 3600) + ":" : "") + p(Math.floor(s / 60) % 60) + ":" + p(s % 60) }
    // Stopwatch
    property real swStart: 0
    property real swBase: 0
    readonly property real elapsed: swBase + (swStart ? now - swStart : 0)

    Item {
        anchors { fill: parent; bottomMargin: 88 }
        visible: root.tab === 0
        Cookie {
            id: face
            width: Math.min(parent.width - 72, 330); height: width
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 32 }
            lobes: 12; depth: 0.04
            color: Theme.primaryContainer
            component Hand: Rectangle {
                property real turn
                x: face.width / 2 - width / 2; y: face.height / 2 - height + width / 2
                radius: width / 2; antialiasing: true
                transformOrigin: Item.Bottom
                transform: Rotation { origin.x: width / 2; origin.y: height - width / 2; angle: turn * 360 }
            }
            Hand { width: 20; height: face.width * 0.26; color: Theme.primaryContainerInk; turn: (root.now.getHours() % 12 + root.now.getMinutes() / 60) / 12 }
            Hand { width: 14; height: face.width * 0.36; color: Theme.primary; turn: (root.now.getMinutes() + root.now.getSeconds() / 60) / 60 }
            Rectangle {
                readonly property real a: root.now.getSeconds() / 60 * 2 * Math.PI
                width: 14; height: 14; radius: 7; color: Theme.tertiary
                x: face.width / 2 + Math.sin(a) * face.width * 0.41 - 7; y: face.height / 2 - Math.cos(a) * face.width * 0.41 - 7
            }
        }
        Column {
            anchors { top: face.bottom; topMargin: 28; horizontalCenter: parent.horizontalCenter }
            Label { anchors.horizontalCenter: parent.horizontalCenter; text: Theme.time(root.now); size: 56 }
            Label { anchors.horizontalCenter: parent.horizontalCenter; text: root.now.toLocaleDateString(Qt.locale(), "dddd, d MMMM"); size: 16; color: Theme.textDim }
        }
    }
    Column {
        visible: root.tab === 1
        anchors { centerIn: parent; verticalCenterOffset: -60 }
        spacing: 28
        readonly property bool idle: !root.timerEnd && !root.timerLeft
        Label { anchors.horizontalCenter: parent.horizontalCenter; text: root.clock(parent.idle ? root.picked * 1000 : root.remaining); size: 84; color: Theme.primary }
        Label { anchors.horizontalCenter: parent.horizontalCenter; visible: root.rang; text: "Time's up"; size: 20; color: Theme.tertiary }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: parent.idle; spacing: 8
            Repeater {
                model: [["−1", -60], ["+1", 60], ["+5", 300], ["+15", 900]]
                MButton { required property var modelData; tonal: true; text: modelData[0]; implicitWidth: 72; onClicked: { root.rang = false; root.picked = Math.max(60, Math.min(86340, root.picked + modelData[1])) } }
            }
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter; spacing: 12
            MButton {
                height: 64; width: 150; corner: 24
                icon: root.timerEnd ? "pause" : "play_arrow"; text: root.timerEnd ? "Pause" : "Start"
                onClicked: { root.rang = false; if (root.timerEnd) { root.timerLeft = root.remaining; root.timerEnd = 0 } else { root.timerEnd = Date.now() + (root.timerLeft || root.picked * 1000); root.timerLeft = 0 } root.tellIsland() }
            }
            MButton { height: 64; tonal: true; icon: "replay"; text: "Reset"; visible: !parent.parent.idle; onClicked: { root.timerEnd = 0; root.timerLeft = 0; root.tellIsland() } }
        }
    }
    Column {
        visible: root.tab === 2
        anchors { centerIn: parent; verticalCenterOffset: -60 }
        spacing: 28
        Label {
            anchors.horizontalCenter: parent.horizontalCenter; size: 76; color: Theme.primary
            text: { const s = Math.floor(root.elapsed / 1000), p = n => String(n).padStart(2, "0"); return p(Math.floor(s / 60)) + ":" + p(s % 60) + "." + Math.floor(root.elapsed / 100) % 10 }
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter; spacing: 12
            MButton { height: 64; width: 150; corner: 24; icon: root.swStart ? "pause" : "play_arrow"; text: root.swStart ? "Pause" : "Start"; onClicked: { if (root.swStart) { root.swBase += Date.now() - root.swStart; root.swStart = 0 } else root.swStart = Date.now() } }
            MButton { height: 64; tonal: true; icon: "replay"; text: "Reset"; visible: root.elapsed > 0; onClicked: { root.swStart = 0; root.swBase = 0 } }
        }
    }
    Rectangle {
        anchors { bottom: parent.bottom; bottomMargin: 12; horizontalCenter: parent.horizontalCenter }
        width: tabs.width + 12; height: 64; radius: 32
        color: Theme.containerHigh
        Row {
            id: tabs
            anchors.centerIn: parent
            Repeater {
                model: ["Clock", "Timer", "Stopwatch"]
                MButton { required property int index; required property string modelData; height: 52; text: modelData; tonal: root.tab === index; filled: false; onClicked: root.tab = index }
            }
        }
    }
}

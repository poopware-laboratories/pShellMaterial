import QtQuick
import QtQuick.Window
import M3
import "Shell"
// The login screen. greetd starts it, and starts the shell for whoever logs in.
Window {
    id: win
    width: 412; height: 892
    visible: true
    visibility: Backend.nested ? Window.Windowed : Window.FullScreen
    title: "Log in"
    Item {
        id: shell
        objectName: "greeter"
        anchors.fill: parent
        property date now: new Date()
        property real barHeight: 36
        property bool keyboardMayCover: false
        property Item keyboardGlass: wall
        property var who: Lock.users[0] || ({ name: "", full: "" })
        property string pin: ""
        property bool typing: false
        property string note: ""
        property bool busy: false
        function go() { busy = true; note = ""; Lock.login(who.name, typing ? pass.text : pin) }
        Timer { interval: 5000; running: true; repeat: true; onTriggered: shell.now = new Date() }
        Connections {
            target: Lock
            function onLoggedIn(error) { shell.busy = false; shell.pin = ""; pass.text = ""; if (error) { shell.note = error; shapes.wrong = true } else Qt.quit() }
        }
        Wallpaper { id: wall; anchors.fill: parent }
        Rectangle { anchors.fill: parent; color: Theme.surface; opacity: 0.6 }
        Label { anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 48 } text: Theme.time(shell.now); size: 56; color: Theme.primary }
        Column {
            anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 132 }
            spacing: 18
            Row {
                anchors.horizontalCenter: parent.horizontalCenter; spacing: 16
                Repeater {
                    model: Lock.users
                    Item {
                        id: face
                        required property var modelData
                        readonly property bool on: shell.who.name === modelData.name
                        width: 92; height: 118
                        Cookie { width: 80; height: 80; anchors.horizontalCenter: parent.horizontalCenter; lobes: 9; color: face.on ? Theme.primary : Theme.secondaryContainer; scale: face.on ? 1 : 0.82
                            Behavior on scale { NumberAnimation { duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springyFast } }
                            Label { anchors.centerIn: parent; text: face.modelData.full.slice(0, 1); size: 34; color: face.on ? Theme.primaryInk : Theme.secondaryContainerInk } }
                        Label { anchors { bottom: parent.bottom; horizontalCenter: parent.horizontalCenter } width: Math.min(implicitWidth, 92); text: face.modelData.full; strong: face.on }
                        MouseArea { anchors.fill: parent; onClicked: { shell.who = face.modelData; shell.pin = ""; pass.text = ""; shell.note = "" } }
                    }
                }
            }
            Label { anchors.horizontalCenter: parent.horizontalCenter; text: shell.busy ? "Logging in" : shell.note || "Enter your password"; color: shell.note ? Theme.error : Theme.text }
            PinShapes { id: shapes; visible: !shell.typing; anchors.horizontalCenter: parent.horizontalCenter; count: shell.pin.length }
            TextBox { id: pass; visible: shell.typing; width: 300; secret: true; hint: "Password"; onAccepted: shell.go() }
            KeyPad { visible: !shell.typing; anchors.horizontalCenter: parent.horizontalCenter; ready: !shell.busy; onKey: k => { shell.note = ""; shapes.wrong = false; shell.pin += k } onErase: shell.pin = shell.pin.slice(0, -1) }
            MButton { anchors.horizontalCenter: parent.horizontalCenter; width: 160; height: 52; text: "Log in"; available: !shell.busy && (shell.typing ? pass.text : shell.pin) !== ""; onClicked: shell.go() }
            MButton { anchors.horizontalCenter: parent.horizontalCenter; filled: false; text: shell.typing ? "Number keys" : "Letters"; onClicked: { shell.typing = !shell.typing; if (shell.typing) pass.input.forceActiveFocus() } }
        }
    }
    Loader { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } source: "Keyboard.qml"; onLoaded: { item.shell = shell; item.navHeight = 12 } }
}

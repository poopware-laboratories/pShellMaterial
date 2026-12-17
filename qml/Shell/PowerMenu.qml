import QtQuick
import M3
// Held power button.
Item {
    id: root
    required property var shell
    property bool shown: false
    property string sure: ""
    anchors.fill: parent
    visible: opacity > 0
    opacity: shown ? 1 : 0
    Behavior on opacity { NumberAnimation { duration: Theme.fast } }
    function open() { sure = ""; shown = true }
    Rectangle { anchors.fill: parent; color: "black"; opacity: Theme.fx ? 0.25 : 0.6 }
    MouseArea { anchors.fill: parent; onClicked: root.shown = false }
    Rectangle {
        anchors.centerIn: parent
        width: 300; height: grid.height + 48; radius: 36
        color: Theme.glass(Theme.container, 0.6)
        scale: root.shown ? 1 : 0.85
        Behavior on scale { NumberAnimation { duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springy } }
        MouseArea { anchors.fill: parent }
        Grid {
            id: grid
            anchors.centerIn: parent
            columns: 2; spacing: 16
            Repeater {
                model: [{ what: "Lock", text: "Lock", icon: "lock" }, { what: "Suspend", text: "Sleep", icon: "bedtime" },
                        { what: "Reboot", text: "Restart", icon: "restart_alt", ask: true }, { what: "PowerOff", text: "Power off", icon: "power_settings_new", ask: true },
                        { what: "Logout", text: "Switch user", icon: "group", ask: true }].filter(m => m.what !== "Suspend" || Power.canSleep).filter(m => m.what !== "Logout" || Lock.users.length > 1 && !root.shell.locked)
                Column {
                    id: choice
                    required property var modelData
                    readonly property bool asking: root.sure === modelData.what
                    spacing: 6
                    Pressable {
                        id: button
                        width: 112; height: 76
                        corner: choice.asking ? 22 : 38; pressedCorner: 16
                        color: choice.asking ? Theme.error : choice.modelData.what === "PowerOff" ? Theme.errorContainer : Theme.secondaryContainer
                        ink: choice.asking ? Theme.surface : choice.modelData.what === "PowerOff" ? Theme.errorContainerInk : Theme.secondaryContainerInk
                        Accessible.name: choice.modelData.text
                        onClicked: {
                            if (choice.modelData.ask && !choice.asking) { root.sure = choice.modelData.what; return }
                            root.shown = false
                            if (choice.modelData.what === "Lock") root.shell.lock(); else Power.act(choice.modelData.what)
                        }
                        MIcon { anchors.centerIn: parent; name: choice.modelData.icon; size: 30; color: parent.ink }
                    }
                    Label { width: 112; horizontalAlignment: Text.AlignHCenter; text: choice.asking ? (choice.modelData.what === "Logout" ? "Closes apps. Sure?" : "Tap again") : choice.modelData.text; size: 13; MouseArea { anchors.fill: parent; onClicked: button.clicked() } }
                }
            }
        }
    }
}

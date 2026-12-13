import QtQuick
import M3
// Tablets and desktops: all apps, the dock, and whatever else is running.
Rectangle {
    id: root
    required property var shell
    readonly property var running: { const ids = []; for (let i = 0; i < shell.windowCount; i++) ids.push(shell.windows.get(i).appId); return ids }
    readonly property var apps: Backend.dock.concat(running.filter((id, i) => running.indexOf(id) === i && !Backend.dock.some(a => a.id === id)).map(id => Backend.app(id)).filter(a => a))
    height: shell.navHeight
    color: Theme.glass(Theme.dark ? Theme.surfaceDim : Theme.containerLow, 0.86)
    MouseArea { anchors.fill: parent }
    Row {
        anchors.centerIn: parent
        height: parent.height; spacing: 6
        IconButton { anchors.verticalCenter: parent.verticalCenter; icon: "apps"; ink: Theme.text; Accessible.name: "All apps"; onClicked: root.shell.settleDrawer(root.shell.drawer < 0.5); onHeld: root.shell.openRecents() }
        Rectangle { width: 1; height: 24; anchors.verticalCenter: parent.verticalCenter; color: Theme.outlineVariant }
        Repeater {
            model: root.apps
            Item {
                id: slot
                required property var modelData
                readonly property bool open: root.running.includes(modelData.id)
                readonly property bool front: !!root.shell.activeFrame && root.shell.activeFrame.appId === modelData.id
                width: 46; height: root.height
                AppIcon {
                    app: slot.modelData; showLabel: false; iconSize: 34; width: 46; height: 34
                    y: (root.height - height) / 2 - 1
                    onLaunch: r => root.shell.taskClicked(slot.modelData, r)
                    onMenu: (cx, top) => root.shell.iconMenu(slot.modelData, cx, top)
                }
                Rectangle { anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 3 } visible: slot.open; width: slot.front ? 18 : 5; height: 3; radius: 1.5; color: slot.front ? Theme.primary : Theme.textDim
                    Behavior on width { NumberAnimation { duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springyFast } } }
            }
        }
    }
}

import QtQuick
import M3
// An open folder: its name, which can be changed, and its apps.
Item {
    id: root
    required property var shell
    property string which: ""
    readonly property var folder: Backend.home.find(a => a.id === which) || null
    readonly property bool shown: !!folder
    onShownChanged: if (!shown) title.focus = false
    function open(app, from) { card.transformOrigin = from.y < height / 2 ? Item.Top : Item.Bottom; title.text = app.label; which = app.id }
    function close() { if (shown && title.text.trim() !== folder.label) Backend.nameFolder(which, title.text); which = "" }
    anchors.fill: parent
    visible: card.opacity > 0
    enabled: shown
    Rectangle { anchors.fill: parent; color: "black"; opacity: 0.4 * card.opacity }
    MouseArea { anchors.fill: parent; onClicked: root.close() }
    Rectangle {
        id: card
        property var apps: []
        Binding on apps { when: root.shown; value: root.folder ? root.folder.folder : []; restoreMode: Binding.RestoreNone }      // kept while it closes
        readonly property int across: Math.min(apps.length, Math.max(3, Math.floor((root.width - 64) / 104)), 5)
        readonly property int down: Math.ceil(apps.length / Math.max(1, across))
        width: Math.max(260, across * 104 + 32); height: Math.min(root.height - 160, grid.contentHeight + 88)
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.max(root.shell.barHeight + 24, (root.height - root.shell.keyboardHeight - height) / 2)
        radius: 28; color: Theme.containerHigh
        opacity: root.shown ? 1 : 0
        scale: root.shown ? 1 : 0.8
        Behavior on opacity { NumberAnimation { duration: Theme.fast } }
        Behavior on scale { NumberAnimation { duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.emphasized } }
        MouseArea { anchors.fill: parent; onClicked: title.focus = false }
        GridView {
            id: grid
            x: 16; y: 20; width: card.across * 104; height: parent.height - 84
            anchors.horizontalCenter: parent.horizontalCenter
            clip: true
            interactive: contentHeight > height
            cellWidth: 104; cellHeight: Theme.cfg.iconSize + (Theme.cfg.labels ? 44 : 20)
            model: card.apps
            delegate: AppIcon {
                required property var modelData
                app: modelData
                width: grid.cellWidth
                onLaunch: r => { root.close(); root.shell.open(modelData, r) }
                onMenu: (cx, top) => root.shell.popup.show(cx, top, [
                    { text: "Take out of folder", icon: "arrow_forward", run: () => Backend.takeFromFolder(modelData.id) },
                    { text: "Change icon", icon: "palette", run: () => { root.close(); root.shell.changeIcon(modelData.id) } }])
            }
        }
        TextInput {
            id: title
            anchors { bottom: parent.bottom; bottomMargin: 18; left: parent.left; right: parent.right; margins: 24 }
            horizontalAlignment: TextInput.AlignHCenter
            maximumLength: 40
            clip: true
            color: Theme.text; selectionColor: Theme.primary
            font { family: Theme.font; pixelSize: 18 }
            onAccepted: focus = false
            Accessible.name: "Folder name"
            Label { anchors.centerIn: parent; visible: !title.text && !title.activeFocus; text: "Name this folder"; size: 16; color: Theme.textDim }
        }
    }
}

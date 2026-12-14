import QtQuick
import M3
// All apps, on a sheet of frosted glass: Shell.qml blurs the scene behind it.
Item {
    id: root
    required property var shell
    property real progress: 0
    property alias query: field.text
    readonly property bool wide: shell.wide
    readonly property var results: {
        const q = field.text.trim().toLowerCase()
        return Backend.apps.filter(a => !q || a.name.toLowerCase().includes(q))
    }
    function focusSearch() { field.forceActiveFocus() }
    function reset() { field.text = ""; field.focus = false; grid.positionViewAtBeginning() }

    MouseArea { anchors.fill: parent; onClicked: root.shell.settleDrawer(false) }
    Rectangle {
        id: sheet
        readonly property real rest: root.shell.barHeight + (root.wide ? 10 : 4)
        width: root.wide ? Math.min(780, root.width * 0.68) : root.width
        height: root.height - rest - (root.wide ? root.shell.navHeight : 0)
        x: (root.width - width) / 2
        y: rest + (1 - root.progress) * root.height
        topLeftRadius: 32; topRightRadius: 32
        color: Theme.glass(Theme.container, 0.5)
        MouseArea { anchors.fill: parent }
        // Pull down anywhere on the sheet that is not scrolling.
        DragHandler {
            target: null
            xAxis.enabled: false
            enabled: grid.atYBeginning
            grabPermissions: PointerHandler.CanTakeOverFromAnything
            onActiveTranslationChanged: if (active) root.shell.dragDrawer(1 - Math.max(0, activeTranslation.y) / root.height)
            onActiveChanged: if (!active) root.shell.settleDrawer(root.progress > 0.85)
        }
        Rectangle { anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 11 } width: 36; height: 4; radius: 2; color: Theme.textDim }
        Rectangle {
            id: search
            x: 14; y: 30; width: parent.width - 28; height: 54; radius: 27
            color: Theme.fx ? Theme.dark ? Qt.rgba(0, 0, 0, 0.32) : Qt.rgba(1, 1, 1, 0.55) : Theme.containerHighest
            MIcon { x: 16; anchors.verticalCenter: parent.verticalCenter; name: "search"; color: Theme.textDim }
            TextInput {
                id: field
                anchors { left: parent.left; leftMargin: 52; right: clear.left; verticalCenter: parent.verticalCenter }
                color: Theme.text
                font { family: Theme.font; pixelSize: 17 }
                clip: true
                selectionColor: Theme.primary
                inputMethodHints: Qt.ImhNoPredictiveText
                onAccepted: if (root.results.length) root.shell.open(root.results[0])
                Keys.onEscapePressed: root.shell.settleDrawer(false)
                Label { visible: !field.text; text: "Search apps"; size: 17; color: Theme.textDim }
            }
            IconButton { id: clear; anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter } visible: field.text !== ""; icon: "close"; onClicked: field.text = "" }
        }
        GridView {
            id: grid
            anchors { top: search.bottom; topMargin: 18; left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 10; rightMargin: letters.shown ? 30 : 10 }
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            readonly property int columns: root.wide ? Math.max(4, Math.floor(width / 118)) : Theme.cfg.drawerColumns
            cellWidth: Math.floor(width / columns)
            cellHeight: Theme.cfg.iconSize + (Theme.cfg.labels ? 50 : 28)
            bottomMargin: Math.max(40, root.shell.keyboardHeight + 12)
            model: root.results
            delegate: AppIcon {
                required property var modelData
                app: modelData
                width: grid.cellWidth
                onLaunch: r => root.shell.open(modelData, r)
                onMenu: (cx, top) => root.shell.iconMenu(modelData, cx, top)
            }
        }
        // Slide along the letters to get to an app.
        Item {
            id: letters
            readonly property var all: {
                const out = [], seen = {}
                root.results.forEach((a, i) => { let c = a.name.normalize("NFD").charAt(0).toUpperCase(); if (c < "A" || c > "Z") c = "#"; if (!seen[c]) { seen[c] = true; out.push({ letter: c, at: i }) } })
                return out
            }
            readonly property bool shown: !field.text && grid.visibleArea.heightRatio < 1 && all.length > 4
            property int now: -1
            visible: shown
            anchors { right: parent.right; top: grid.top; bottom: parent.bottom; bottomMargin: 40 }
            width: 30
            readonly property real step: Math.min(26, height / all.length)
            Repeater {
                model: letters.all
                Label {
                    required property var modelData
                    required property int index
                    width: letters.width; height: letters.step; y: index * letters.step
                    horizontalAlignment: Text.AlignHCenter
                    text: modelData.letter; size: 11; strong: true
                    color: index === letters.now ? Theme.primary : Theme.textDim
                }
            }
            MouseArea {
                anchors.fill: parent
                preventStealing: true
                function go(y) {
                    const i = Math.max(0, Math.min(letters.all.length - 1, Math.floor(y / letters.step)))
                    if (i !== letters.now) { letters.now = i; grid.positionViewAtIndex(letters.all[i].at, GridView.Beginning) }
                }
                onPressed: e => go(e.y)
                onPositionChanged: e => go(e.y)
                onReleased: letters.now = -1
                onCanceled: letters.now = -1
            }
            Rectangle {
                visible: letters.now >= 0
                x: -72; y: Math.max(0, letters.now * letters.step - 20)
                width: 56; height: 56; radius: 28; bottomRightRadius: 6
                color: Theme.primary
                Label { anchors.centerIn: parent; text: letters.now >= 0 ? letters.all[letters.now].letter : ""; size: 26; color: Theme.primaryInk }
            }
        }
        Rectangle {
            visible: grid.visibleArea.heightRatio < 1 && !letters.shown
            anchors.right: parent.right; width: 4; radius: 2
            color: Theme.textDim
            y: grid.y + grid.visibleArea.yPosition * grid.height; height: grid.visibleArea.heightRatio * grid.height
            opacity: grid.moving ? 0.9 : 0.35
            Behavior on opacity { NumberAnimation { duration: Theme.medium } }
        }
        Label { anchors.centerIn: parent; visible: root.results.length === 0; text: "No apps match “" + field.text + "”"; size: 16; color: Theme.textDim }
    }
}

import QtQuick
import QtWayland.Compositor
import QtWayland.Compositor.XdgShell
import M3
// The Terminal app. Poopterm draws the text; its own tabs, menus and key bar are
// switched off (see terminal.py) and these take their place. Each tab is a window of it.
Rectangle {
    id: root
    property var shell
    property var frame
    property int wid
    property var surface                      // the first tab
    property var surfaces: ({})
    property int nextTab: 0
    property int current: 0
    property bool ctrl: false
    property bool alt: false
    readonly property bool takesTabs: true
    readonly property bool active: shell.activeWid === wid && !shell.locked
    readonly property bool drawn: !!page && page.item.width > 0
    readonly property color topColor: Theme.surface
    readonly property color bottomColor: keys.visible ? Theme.containerLow : Theme.surface
    readonly property var page: { tabs.count; return pages.itemAt(current) }
    readonly property bool typing: frame.keyboard > 0
    // Poopterm keeps this much at the bottom for a key bar of its own, which ours covers.
    readonly property int ownBar: 44
    color: Theme.surface

    function addTab(s) { surfaces[nextTab] = s; tabs.append({ uid: nextTab++ }); select(tabs.count - 1) }
    function select(i) { current = Math.max(0, Math.min(tabs.count - 1, i)); focusApp() }
    function drop(uid) {
        for (let i = 0; i < tabs.count; i++) if (tabs.get(i).uid === uid) {
            delete surfaces[uid]
            tabs.remove(i)
            if (!tabs.count) return shell.forget(wid)
            select(i < current ? current - 1 : current)
        }
    }
    function focusApp() { if (active && page) Qt.callLater(() => { if (page) { Backend.focusMoves(); page.item.takeFocus(page.surface.seat) } }) }
    function requestClose() { for (let i = 0; i < tabs.count; i++) surfaces[tabs.get(i).uid].toplevel.sendClose() }
    function back() { if (!typing) return false; Qt.inputMethod.hide(); return true }
    function send(key, shift) {
        if (!page) return
        Backend.pressKey(page.item, key, ctrl, alt, !!shift)
        ctrl = alt = false
    }
    function zoom(key) { ctrl = true; alt = false; send(key) }
    onActiveChanged: { ctrl = alt = false; focusApp() }
    Component.onCompleted: addTab(surface)
    // With Ctrl or Alt lit, the next thing typed becomes a key press with them held.
    readonly property bool catching: active && (ctrl || alt) && !!page
    onCatchingChanged: Backend.catchNext(catching ? page.item : null)
    Connections { target: Backend; function onCaught(key, shift) { if (root.catching) root.send(key, shift) } }

    ListModel { id: tabs }
    Repeater {
        id: pages
        model: tabs
        Item {
            id: tab
            required property int index
            required property int uid
            readonly property var surface: root.surfaces[uid]
            readonly property alias item: item
            readonly property string title: String(surface.toplevel.title || "").replace(/\s*[-–—|·]?\s*poopterm\s*$/i, "") || (tabs.count > 1 ? "Shell " + (index + 1) : "Shell")
            y: bar.y + bar.height
            width: root.width
            height: root.height - y - Math.max(root.frame.insetBottom, root.frame.keyboard) - (keys.visible ? keys.height : 0)
            clip: true
            visible: index === root.current
            function size() { if (width > 0 && height > 0) surface.toplevel.sendMaximized(Qt.size(width, Math.round(height) + root.ownBar)) }
            onWidthChanged: Qt.callLater(size)
            onHeightChanged: Qt.callLater(size)
            Component.onCompleted: Qt.callLater(size)
            ShellSurfaceItem {
                id: item
                objectName: "surface-" + tab.surface.toplevel.appId
                moveItem: Item {}
                shellSurface: tab.surface.xdgSurface
                autoCreatePopupItems: true
                onSurfaceDestroyed: root.drop(tab.uid)
            }
        }
    }

    Rectangle {
        id: bar
        y: root.frame.insetTop
        width: parent.width; height: 52
        color: Theme.surface
        ListView {
            id: strip
            anchors { left: parent.left; leftMargin: 8; right: add.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
            height: 40; spacing: 6; clip: true
            orientation: ListView.Horizontal
            boundsBehavior: Flickable.StopAtBounds
            model: tabs
            currentIndex: root.current
            highlightFollowsCurrentItem: false
            onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)
            delegate: Pressable {
                id: chip
                required property int index
                readonly property bool chosen: index === root.current
                readonly property var tab: pages.itemAt(index)
                // One tab has the bar to itself; more share it, down to a readable width.
                width: Math.max(112, Math.min(220, (strip.width - (tabs.count - 1) * 6) / tabs.count)); height: 40
                corner: chosen ? 20 : 12; pressedCorner: 10
                color: chosen ? Theme.secondaryContainer : Theme.containerHigh
                Accessible.name: title.text
                onClicked: root.select(index)
                Behavior on width { NumberAnimation { duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springy } }
                Label { id: title; anchors { left: parent.left; leftMargin: 16; right: shut.visible ? shut.left : parent.right; rightMargin: shut.visible ? 0 : 14; verticalCenter: parent.verticalCenter } text: chip.tab ? chip.tab.title : ""; strong: chip.chosen; color: chip.chosen ? Theme.secondaryContainerInk : Theme.textDim }
                IconButton { id: shut; visible: chip.chosen && tabs.count > 1; anchors { right: parent.right; rightMargin: 2; verticalCenter: parent.verticalCenter } width: 36; height: 36; iconSize: 16; icon: "close"; ink: Theme.secondaryContainerInk; Accessible.name: "Close tab"; onClicked: chip.tab.surface.toplevel.sendClose() }
            }
        }
        IconButton { id: add; anchors { right: more.left; verticalCenter: parent.verticalCenter } width: 44; height: 44; icon: "add"; ink: Theme.text; Accessible.name: "New tab"; onClicked: Backend.launch(root.frame.appId) }
        IconButton {
            id: more
            anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
            width: 44; height: 44; icon: "tune"; ink: Theme.text; Accessible.name: "Terminal options"
            onClicked: { const p = mapToItem(null, width / 2, height); root.shell.popup.show(p.x, p.y, [
                { text: "Larger text", icon: "add", run: () => root.zoom(Qt.Key_Equal) },
                { text: "Smaller text", icon: "remove", run: () => root.zoom(Qt.Key_Minus) },
                { text: "Paste", icon: "content_paste", run: () => { root.ctrl = true; root.send(Qt.Key_V, true) } },
                { text: "Terminal settings", icon: "settings", run: () => root.shell.openSettings("Terminal") }]) }
        }
    }

    // What phones' keyboards lack.
    Rectangle {
        id: keys
        visible: root.typing && Theme.cfg.termKeys
        y: root.height - Math.max(root.frame.insetBottom, root.frame.keyboard) - height
        width: parent.width; height: 48
        color: Theme.containerLow
        Flickable {
            anchors { fill: parent; leftMargin: 6; rightMargin: 6 }
            contentWidth: row.width
            boundsBehavior: Flickable.StopAtBounds
            clip: true
            Row {
                id: row
                height: parent.height; spacing: 5
                Repeater {
                    model: [["Esc", Qt.Key_Escape], ["Tab", Qt.Key_Tab], ["Ctrl"], ["Alt"], ["←", Qt.Key_Left], ["↓", Qt.Key_Down], ["↑", Qt.Key_Up], ["→", Qt.Key_Right],
                            ["/", Qt.Key_Slash], ["-", Qt.Key_Minus], ["|", Qt.Key_Backslash, true], ["~", Qt.Key_QuoteLeft, true], ["Home", Qt.Key_Home], ["End", Qt.Key_End], ["PgUp", Qt.Key_PageUp], ["PgDn", Qt.Key_PageDown]]
                    Pressable {
                        id: key
                        required property var modelData
                        readonly property string mod: modelData.length === 1 ? modelData[0].toLowerCase() : ""
                        readonly property bool lit: mod !== "" && root[mod]
                        anchors.verticalCenter: parent.verticalCenter
                        width: modelData[0].length > 1 ? 52 : 40; height: 36
                        corner: lit ? 18 : 12; pressedCorner: 8
                        color: lit ? Theme.primary : Theme.containerHighest
                        Accessible.name: modelData[0]
                        function press() { if (mod) root[mod] = !root[mod]; else root.send(modelData[1], !!modelData[2]) }
                        onClicked: press()
                        onHeld: if (!mod) repeat.start()
                        Timer { id: repeat; interval: 60; repeat: true; onTriggered: if (key.pressed) key.press(); else stop() }
                        Label { anchors.centerIn: parent; text: key.modelData[0]; size: 13; strong: true; color: key.lit ? Theme.primaryInk : Theme.text }
                    }
                }
            }
        }
    }
}

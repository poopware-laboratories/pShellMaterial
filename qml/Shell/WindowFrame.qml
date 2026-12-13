import QtQuick
import QtQuick.Effects
import M3
// One app window: fullscreen, or morphing to and from its launcher icon.
Item {
    id: root
    required property var shell
    required property int wid
    required property string appId
    required property string source
    property rect origin: Qt.rect(width / 2 - 28, height * 0.7, 56, 56)
    property bool instant: false
    readonly property bool active: shell.activeWid === wid
    readonly property alias content: content
    // What the status bar sits on, and whether the app wants it gone.
    readonly property color topColor: loader.item && loader.item.topColor !== undefined ? loader.item.topColor : loader.item ? loader.item.color : Theme.surface
    readonly property color bottomColor: loader.item && loader.item.bottomColor !== undefined ? loader.item.bottomColor : topColor
    readonly property bool drawn: !!loader.item && (loader.item.drawn === undefined || loader.item.drawn)
    readonly property bool fullscreen: !!(loader.item && loader.item.fullscreen)
    property real openness: 0
    readonly property real drag: active ? shell.navDrag : 0
    readonly property bool animating: openness < 1 || drag > 0

    // On large screens windows can float, with a title bar of our own.
    required property int index
    property bool minimised: false
    property bool maximised: !shell.floatWindows
    readonly property bool titled: shell.floats && !fullscreen
    readonly property bool floating: titled && !maximised
    property rect geom: {
        const w = Math.min(900, shell.width * 0.56), h = Math.min(680, (shell.height - shell.barHeight - shell.navHeight) * 0.8), n = wid % 6
        return Qt.rect(Math.round((shell.width - w) / 2 + (n - 2) * 34), Math.round(shell.barHeight + 16 + n * 26), Math.round(w), Math.round(h))
    }
    readonly property real keyboard: active ? shell.keyboardPush : 0
    // Space the window's own content must leave free.
    readonly property real insetTop: (floating ? 0 : shell.barHeight) + (titled ? 36 : 0)
    readonly property real insetBottom: floating ? 0 : fullscreen ? 0 : shell.navHeight
    readonly property bool shown: shell.floats ? !minimised : active

    x: floating ? geom.x : 0
    y: !floating ? 0 : keyboard > 0 ? Math.max(shell.barHeight, Math.min(geom.y, shell.height - keyboard - height)) : geom.y
    width: floating ? geom.width : shell.width
    height: floating ? geom.height : shell.height
    enabled: shown && !shell.recentsOpen
    visible: openness > 0 || shell.recentsShown
    opacity: shell.recentsShown ? 0 : Math.min(1, openness * 4)
    z: shell.floats ? index : active ? 1 : 0

    function settle() { anim.stop(); if (instant) { openness = shown ? 1 : 0; instant = false } else { anim.to = shown ? 1 : 0; anim.start() } }
    onShownChanged: settle()
    Component.onCompleted: settle()
    NumberAnimation { id: anim; target: root; property: "openness"; duration: Theme.slow; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.emphasized }

    function lerp(a, b, t) { return a + (b - a) * t }
    function back() {
        if (loader.item && loader.item.back) return loader.item.back()
        return false
    }
    function addTab(surface) { if (!loader.item || !loader.item.takesTabs) return false; loader.item.addTab(surface); return true }
    function requestClose() { if (loader.item && loader.item.requestClose) loader.item.requestClose(); else shell.forget(wid) }

    Item {
        width: root.width; height: root.height
        readonly property real cx: root.lerp(root.origin.x - root.x + root.origin.width / 2, root.width / 2, root.openness)
        readonly property real cy: root.lerp(root.origin.y - root.y + root.origin.height / 2, root.height / 2, root.openness)
        x: cx - width / 2
        y: cy - height / 2 - root.drag * root.height * 0.12
        scale: root.lerp(root.origin.width / root.width, 1, root.openness) * (1 - 0.45 * root.drag)

        layer.enabled: (root.animating || root.floating) && root.opacity > 0
        layer.effect: MultiEffect { maskEnabled: true; maskSource: mask; maskThresholdMin: 0.5; maskSpreadAtMin: 1 }

        Item {
            id: content
            anchors.fill: parent
            Rectangle { anchors.fill: parent; color: Theme.surface }
            Loader {
                id: loader
                anchors.fill: parent
                Component.onCompleted: {
                    const surface = root.shell.surfaces[root.wid]
                    if (surface) setSource(root.appId === "poopterm" ? "TerminalWindow.qml" : "WaylandWindow.qml", { shell: root.shell, frame: root, wid: root.wid, surface: surface })
                    else { source = root.source; item.topInset = Qt.binding(() => root.insetTop); item.bottomInset = Qt.binding(() => Math.max(root.insetBottom, root.floating ? 0 : root.keyboard)) }
                }
            }
            Item {
                id: title
                visible: root.titled
                y: root.floating ? 0 : root.shell.barHeight
                width: parent.width; height: 36
                readonly property color ink: root.shell.inkOn(root.topColor)
                MouseArea {
                    anchors.fill: parent
                    property point from
                    onPressed: e => { root.shell.activate(root.wid); from = Qt.point(e.x, e.y) }
                    onPositionChanged: e => {
                        if (!root.floating) { if (e.y - from.y > 16) { const g = root.geom; root.maximised = false; root.geom = Qt.rect(root.mapToItem(null, e.x, 0).x - g.width / 2, root.shell.barHeight, g.width, g.height); from.x = g.width / 2 } return }
                        const g = root.geom
                        root.geom = Qt.rect(Math.max(90 - g.width, Math.min(root.shell.width - 90, g.x + e.x - from.x)), Math.max(root.shell.barHeight, Math.min(root.shell.height - root.shell.navHeight - 36, g.y + e.y - from.y)), g.width, g.height)
                    }
                    onReleased: if (root.floating && root.geom.y <= root.shell.barHeight) root.maximised = true      // dropped on the top edge
                    onDoubleClicked: root.maximised = !root.maximised
                }
                Label { x: 16; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 140; text: { const a = Backend.app(root.appId); return a ? a.name : "" } size: 13; strong: true; color: title.ink }
                Row {
                    anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
                    IconButton { width: 34; height: 32; iconSize: 17; icon: "expand_more"; ink: title.ink; Accessible.name: "Minimise"; onClicked: root.shell.minimise(root.wid) }
                    IconButton { width: 34; height: 32; iconSize: 16; icon: root.maximised ? "apps" : "fullscreen"; ink: title.ink; Accessible.name: "Maximise"; onClicked: root.maximised = !root.maximised }
                    IconButton { width: 34; height: 32; iconSize: 17; icon: "close"; ink: title.ink; Accessible.name: "Close"; onClicked: root.requestClose() }
                }
            }
        }
    }
    Item {
        id: mask
        width: root.width; height: root.height
        visible: false
        layer.enabled: true     // no texture is made until the effect above samples it
        Rectangle {
            width: parent.width
            height: root.lerp(parent.width, parent.height, root.openness)
            anchors.centerIn: parent
            radius: Math.max(root.lerp(parent.width / 2, 0, root.openness), 36 * Math.min(1, root.drag * 6), root.floating ? 16 : 0)
        }
    }
    Rectangle { anchors.fill: parent; visible: root.floating && root.openness === 1; color: "transparent"; radius: 16; border { width: 1; color: root.active ? Theme.outline : Theme.outlineVariant } }
    MouseArea {
        // First press brings a window forward, and still reaches the app.
        anchors.fill: parent
        enabled: root.shell.floats && !root.active
        onPressed: e => { root.shell.activate(root.wid); e.accepted = false }
    }
    Repeater {
        model: root.floating ? [[1, 0], [0, 1], [-1, 0], [1, 1], [-1, 1]] : []
        MouseArea {
            required property var modelData
            readonly property int h: modelData[0]
            readonly property int v: modelData[1]
            property rect start
            property point from
            z: h && v ? 2 : 1
            x: h > 0 ? root.width - (v ? 14 : 4) : h < 0 ? (v ? -6 : -6) : 0
            y: v ? root.height - (h ? 14 : 4) : 36
            width: h ? (v ? 20 : 10) : root.width; height: v ? (h ? 20 : 10) : root.height - 36
            preventStealing: true
            cursorShape: h && v ? (h > 0 ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor) : h ? Qt.SizeHorCursor : Qt.SizeVerCursor
            onPressed: e => { root.shell.activate(root.wid); start = root.geom; from = mapToItem(null, e.x, e.y) }
            onPositionChanged: e => {
                const p = mapToItem(null, e.x, e.y), w = Math.max(320, start.width + (p.x - from.x) * h)
                root.geom = Qt.rect(h < 0 ? start.x + start.width - w : start.x, start.y, h ? w : start.width, v ? Math.max(240, start.height + p.y - from.y) : start.height)
            }
        }
    }
}

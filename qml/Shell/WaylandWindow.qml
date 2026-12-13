import QtQuick
import QtWayland.Compositor
import QtWayland.Compositor.XdgShell
import M3
// A window of another process. The app is laid out below the status bar and above
// the pill; the strips around it take the app's own edge colours, so it looks
// edge to edge without anything drawing over it.
Rectangle {
    id: root
    property var shell
    property var frame
    property int wid
    property var surface
    property bool fullscreen: false
    readonly property bool keepAwake: !!surface && surface.xdgSurface.surface.inhibitsIdle
    property color topColor: Theme.surface
    property color bottomColor: topColor
    readonly property bool drawn: item.width > 0 && item.height > 0    // the app has shown something
    readonly property bool active: shell.activeWid === wid && !shell.locked
    // "Save changes?" and the like keep their own size, centred on a dim page.
    readonly property bool dialog: !!surface && !!surface.toplevel.parentToplevel
    readonly property bool cutout: Theme.cfg.cutout !== "none"
    readonly property real inset: fullscreen && !cutout ? 0 : frame.insetTop
    readonly property real keyboard: frame.floating ? 0 : frame.keyboard
    readonly property real room: Math.max(100, height - inset - (keyboard > 0 ? keyboard : frame.insetBottom))
    // Desktop apps can refuse to be this narrow (Firefox stops at 500). Shrink those so nothing is cut off.
    readonly property real fit: Math.max(0.4, Math.min(1, width / Math.max(1, item.width), dialog ? room / Math.max(1, item.height) : 1))
    onFitChanged: configure()
    color: fullscreen ? "black" : topColor
    Binding { target: root; property: "topColor"; value: Qt.darker(Theme.surface, 1.15); when: root.dialog }
    Behavior on color { ColorAnimation { duration: Theme.fast } }

    // Later, because Qt answers "leave full screen" itself with "pick any size", and the last word wins.
    function configure() { Qt.callLater(sendSize) }
    function sendSize() {
        if (width <= 0 || !surface) return
        if (dialog) surface.toplevel.sendConfigure(Qt.size(item.width > width ? width : 0, item.height > room ? room : 0), [XdgToplevel.ActivatedState])
        else if (fullscreen) surface.toplevel.sendFullscreen(Qt.size(width, Math.round(room / fit)))
        else if (frame.floating) surface.toplevel.sendConfigure(Qt.size(width, Math.round(room / fit)), active ? [XdgToplevel.ActivatedState] : [])
        else surface.toplevel.sendMaximized(Qt.size(width, Math.round(room / fit)))
    }
    onSurfaceChanged: configure()
    onWidthChanged: configure()
    onRoomChanged: configure()
    onFullscreenChanged: configure()
    onActiveChanged: { focusApp(); if (frame.floating) configure() }
    Connections { target: root.frame; function onFloatingChanged() { root.configure() } }
    Component.onCompleted: focusApp()
    function focusApp() { if (active && surface) { Backend.focusMoves(); item.takeFocus(surface.seat); sampler.restart() } }
    function requestClose() { surface.toplevel.sendClose() }
    function back() { Backend.focusMoves(); surface.seat.sendKeyEvent(Qt.Key_Back, true); surface.seat.sendKeyEvent(Qt.Key_Back, false); return true }

    Rectangle { visible: !root.fullscreen && !root.dialog; anchors.bottom: parent.bottom; width: parent.width; height: root.frame.insetBottom; color: root.bottomColor; Behavior on color { ColorAnimation { duration: Theme.fast } } }
    Connections {
        target: root.surface ? root.surface.toplevel : null
        function onSetFullscreen() { root.fullscreen = true }
        function onUnsetFullscreen() { root.fullscreen = false }
        function onSetMaximized() { if (root.shell.floats) root.frame.maximised = true }
        function onUnsetMaximized() { if (root.shell.floats) root.frame.maximised = false }
        function onSetMinimized() { root.shell.minimise(root.wid) }
    }
    ShellSurfaceItem {
        id: item
        objectName: "surface-" + (root.surface ? root.surface.toplevel.appId : "")
        transformOrigin: Item.TopLeft
        scale: root.fit
        x: root.dialog ? Math.round((root.width - width * scale) / 2) : 0
        y: root.inset + (root.dialog ? Math.max(0, Math.round((root.room - height * scale) / 2)) : 0)
        onWidthChanged: if (root.dialog && width > root.width) root.configure()
        moveItem: Item {}         // Qt would otherwise move maximised windows to 0,0, under the status bar
        shellSurface: root.surface ? root.surface.xdgSurface : null
        autoCreatePopupItems: true
        onSurfaceDestroyed: root.shell.forget(root.wid)
    }

    // Look at a thin row near the app's top and bottom edges every so often.
    component Edge: ShaderEffectSource {
        property real at
        visible: false
        live: false
        width: 16; height: 1
        sourceItem: item
        sourceRect: Qt.rect(item.width * 0.06, at, Math.max(1, item.width * 0.88), 1)
        textureSize: Qt.size(16, 1)
        function look(found) { scheduleUpdate(); grabToImage(r => { const c = Backend.edgeColor(r.image); if (c) found(c) }, Qt.size(16, 1)) }
    }
    Edge { id: topEdge; at: 4 }
    Edge { id: bottomEdge; at: Math.max(0, item.height - 4) }
    Timer {
        id: sampler
        property int round: 0
        interval: 500
        repeat: true
        running: root.active && !root.dialog && !root.fullscreen && !root.shell.recentsOpen
        onRunningChanged: round = 0
        onTriggered: {
            interval = ++round < 6 ? 500 : 2500       // settle quickly, then stay cheap
            topEdge.look(c => root.topColor = c)
            if (root.keyboard === 0) bottomEdge.look(c => root.bottomColor = c)
        }
    }
}

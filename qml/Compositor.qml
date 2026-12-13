import QtQuick
import QtQuick.Window
import QtWayland.Compositor
import QtWayland.Compositor.XdgShell
import "Shell"
// The shell as a Wayland compositor. Linux only.
WaylandCompositor {
    id: comp
    socketName: Backend.waylandSocket
    Component.onCompleted: Backend.watchKeys(comp, output.window)
    WaylandOutput {
        id: output
        sizeFollowsWindow: true
        scaleFactor: Backend.scale
        window: Window {
            visible: true
            visibility: Backend.nested ? Window.Windowed : Window.FullScreen
            width: 412; height: 892
            color: "black"
            WaylandMouseTracker {
                anchors.fill: parent
                windowSystemCursorEnabled: Backend.nested
                Shell {
                    id: shell
                    objectName: "shell"
                    anchors.fill: parent
                    onSurfaceActivated: s => { Backend.focusMoves(); if (!s) { comp.defaultSeat.keyboardFocus = null; shell.forceActiveFocus() } }
                }
                Loader { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } source: "Keyboard.qml"; z: 10; onLoaded: { item.shell = shell; item.navHeight = shell.navHeight; shell.keyboardHeight = Qt.binding(() => item.height); shell.keyboardPush = Qt.binding(() => item.push ? item.height : 0) } }
            }
        }
    }
    XdgShell {
        onToplevelCreated: (toplevel, xdgSurface) => {
            // The parent, if any, arrives just after this, and dialogs pick their own size.
            Qt.callLater(() => {
                if (toplevel && !toplevel.parentToplevel) toplevel.sendMaximized(Qt.size(shell.width, shell.height - shell.barHeight - shell.navHeight))
            })
            // app_id and title are only reliable once the client has drawn.
            const surface = xdgSurface.surface
            const added = () => {
                if (!surface.hasContent) return
                surface.hasContentChanged.disconnect(added)
                shell.addSurface({ surface, xdgSurface, toplevel, appId: toplevel.appId, title: toplevel.title, seat: comp.defaultSeat })
            }
            surface.hasContentChanged.connect(added)
        }
    }
    IdleInhibitManagerV1 {}
    XdgDecorationManagerV1 { preferredMode: XdgToplevel.ServerSideDecoration }
    // On-screen keyboard: GTK uses v3, Qt uses v2 or its own protocol.
    TextInputManager {}
    TextInputManagerV3 {}
    QtTextInputMethodManager {}
}

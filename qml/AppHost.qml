import QtQuick
import QtQuick.Window
import M3
// A bundled app running as its own process (a normal Wayland client).
Window {
    id: win
    width: 412; height: 832
    visible: true
    title: Backend.appName
    color: Theme.surface
    Loader { id: app; anchors.fill: parent; focus: true; source: Backend.appSource }
    Item { focus: !app.activeFocus; Keys.onBackPressed: if (!app.item.back()) win.close() }
}

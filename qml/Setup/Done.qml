import QtQuick
import M3
Section {
    id: root
    property var shell
    readonly property bool wide: !!shell && shell.wide
    ListRow { icon: "apps"; title: "All your apps"; subtitle: root.wide ? "The first button in the taskbar" : "Swipe up on the home screen" }
    ListRow { visible: !root.wide; icon: "home"; title: "Go home"; subtitle: "Swipe up from the bottom edge. Hold to see open apps." }
    ListRow { icon: "tune"; title: "Quick settings"; subtitle: "Pull down from the top edge" }
    ListRow { icon: "settings"; title: "Change your mind"; subtitle: "Everything here is in Settings too" }
}

import QtQuick
import M3
// Background of a glyph icon, in the chosen shape. Matches icons.py.
Item {
    id: root
    property color color
    readonly property string shape: Theme.cfg.iconShape
    Rectangle {
        anchors.fill: parent
        visible: root.shape !== "cookie"
        color: root.color
        radius: width * ({ circle: 0.5, squircle: 0.36, rounded: 0.22, square: 0.06 }[root.shape] || 0)
    }
    Loader {
        anchors.fill: parent
        active: root.shape === "cookie"
        sourceComponent: Cookie { color: root.color }
    }
}

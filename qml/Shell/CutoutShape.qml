import QtQuick
import M3
// The camera hole or notch. Black in the desktop preview, where no real one
// exists; on a phone only an outline, for lining the settings up with the glass.
Rectangle {
    id: root
    property var cut: Theme.cfg
    property real factor: 1           // scale for miniature previews
    property bool solid: Backend.preview
    readonly property bool attached: cut.cutout !== "hole"
    visible: cut.cutout !== "none" && (solid || cut.cutOutline)
    x: (parent.width - 0) * cut.cutX - width / 2
    y: attached ? -1 : cut.cutY * factor
    width: cut.cutW * factor
    height: (cut.cutH + (attached ? cut.cutY : 0)) * factor
    color: solid ? "black" : "transparent"
    border { width: cut.cutOutline ? 2 : 0; color: Theme.error }
    radius: Math.min(width, height) / 2
    topLeftRadius: attached ? 0 : radius
    topRightRadius: attached ? 0 : radius
    bottomLeftRadius: cut.cutout === "notch" ? Math.min(22 * factor, height / 2) : radius
    bottomRightRadius: bottomLeftRadius
    // The preview shows the lenses, which would otherwise be lost in the island.
    Repeater {
        model: root.cut.cutout === "hole" && Backend.preview ? (root.cut.cutW > root.cut.cutH * 1.8 ? 2 : 1) : 0
        Rectangle {
            required property int index
            readonly property real d: root.cut.cutH * root.factor
            width: d * 0.62; height: width; radius: width / 2
            anchors.verticalCenter: parent.verticalCenter
            x: (index ? parent.width - d : 0) + (root.cut.cutW > root.cut.cutH * 1.8 ? d : parent.width) / 2 - width / 2
            color: "#0c1420"; border { width: 1; color: "#2c3a52" }
        }
    }
}

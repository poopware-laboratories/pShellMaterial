import QtQuick
import M3
// Ready-made accent colours.
Rectangle {
    id: root
    readonly property var seeds: ["#4285f4", "#6750a4", "#b3261e", "#c2571a", "#8a7a00", "#3c7d3f", "#00796b", "#b0418f"]
    width: parent ? parent.width : 0; height: 138; radius: 4
    color: Theme.containerLow
    Grid {
        anchors.centerIn: parent
        columns: 4; columnSpacing: 26; rowSpacing: 12
        Repeater {
            model: root.seeds
            Rectangle {
                id: swatch
                required property string modelData
                readonly property bool on: Theme.cfg.seed === modelData
                width: 50; height: 50; radius: on ? 16 : 25
                color: modelData
                Behavior on radius { NumberAnimation { duration: Theme.fast } }
                MIcon { anchors.centerIn: parent; visible: swatch.on; name: "check"; color: "white" }
                Accessible.role: Accessible.Button
                Accessible.name: modelData
                MouseArea { anchors.fill: parent; onClicked: Backend.set("seed", swatch.modelData) }
            }
        }
    }
}

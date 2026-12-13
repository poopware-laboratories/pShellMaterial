import QtQuick
import M3
// Green while charging, yellow when getting low, red when nearly empty.
Item {
    id: root
    property int level: 100
    property bool charging: false
    property bool number: true
    property color ink: Theme.text
    property bool small: false
    readonly property bool inkLight: 0.2126 * ink.r + 0.7152 * ink.g + 0.0722 * ink.b > 0.5
    readonly property string mood: charging ? "good" : level <= 15 ? "bad" : level <= 30 ? "low" : ""
    readonly property color fill: ({ good: inkLight ? "#4ade80" : "#1f9d4d", low: inkLight ? "#facc15" : "#e6a700", bad: inkLight ? "#ff6b5e" : "#d93025" })[mood] || ink
    readonly property bool fillLight: 0.2126 * fill.r + 0.7152 * fill.g + 0.0722 * fill.b > 0.5
    component Face: Item {
        id: face
        property color ink
        width: body.width; height: body.height
        Row {
            anchors.centerIn: parent
            Text { visible: root.number; anchors.verticalCenter: parent.verticalCenter; text: root.level; color: face.ink; font { family: Theme.font; pixelSize: 11; weight: Font.Bold } }
            MIcon { visible: root.charging; anchors.verticalCenter: parent.verticalCenter; name: "bolt"; size: root.number ? 10 : 13; color: face.ink }
        }
    }
    implicitWidth: body.width + 3.5; implicitHeight: 15
    Rectangle {
        id: body
        width: (root.small ? 23 : 27) + (root.charging && root.number ? 9 : 0); height: 15; radius: 5
        color: Theme.alpha(root.mood ? root.fill : root.ink, 0.34)
        clip: true
        Face { ink: root.ink }
        Rectangle {
            width: Math.max(4, parent.width * root.level / 100); height: parent.height
            radius: 5; topRightRadius: root.level > 94 ? 5 : 1.5; bottomRightRadius: topRightRadius
            color: root.fill
            clip: true
            Behavior on width { NumberAnimation { duration: Theme.slow } }
            Behavior on color { ColorAnimation { duration: Theme.medium } }
            Face { ink: root.fillLight ? "#101510" : "white" }       // the same text again, readable on the fill
        }
    }
    Rectangle { x: body.width + 1; anchors.verticalCenter: parent.verticalCenter; width: 2; height: 6; radius: 1; color: root.level >= 99 ? root.fill : body.color }
}

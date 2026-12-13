import QtQuick
import M3
Item {
    id: root
    anchors.fill: parent
    property var items: []
    property bool shown: false
    visible: card.opacity > 0
    enabled: shown
    function show(x, y, list) {
        items = list
        card.x = Math.max(12, Math.min(width - card.width - 12, x - card.width / 2))
        const h = list.length * 52 + 12
        card.y = y - h - 10 > 40 ? y - h - 10 : y + 70
        shown = true
    }
    MouseArea { anchors.fill: parent; onPressed: root.shown = false }
    Rectangle {
        id: card
        width: 232; height: col.height + 12; radius: 20
        color: Theme.container
        border { width: 1; color: Theme.outlineVariant }
        opacity: root.shown ? 1 : 0
        scale: root.shown ? 1 : 0.85
        Behavior on opacity { NumberAnimation { duration: Theme.fast } }
        Behavior on scale { NumberAnimation { duration: Theme.fast; easing.type: Easing.OutCubic } }
        Column {
            id: col
            x: 6; y: 6; width: parent.width - 12
            Repeater {
                model: root.items
                Pressable {
                    required property var modelData
                    width: col.width; height: 52; corner: 14
                    Accessible.name: modelData.text
                    onClicked: { root.shown = false; modelData.run() }
                    MIcon { x: 12; anchors.verticalCenter: parent.verticalCenter; name: parent.modelData.icon; size: 22; color: Theme.textDim }
                    Label { x: 48; anchors.verticalCenter: parent.verticalCenter; text: parent.modelData.text; size: 15 }
                }
            }
        }
    }
}

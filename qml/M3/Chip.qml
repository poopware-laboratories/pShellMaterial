import QtQuick
Pressable {
    id: root
    property string text
    property bool selected: false
    corner: selected ? height / 2 : 12
    pressedCorner: 8
    color: selected ? Theme.primary : Theme.containerHighest
    ink: selected ? Theme.primaryInk : Theme.text
    implicitHeight: 40
    implicitWidth: label.implicitWidth + 32
    Accessible.name: text
    Label { id: label; anchors.centerIn: parent; text: root.text; strong: root.selected; color: root.ink }
}

import QtQuick
Rectangle {
    id: root
    property bool checked
    signal toggled(bool on)
    implicitWidth: 52; implicitHeight: 32
    radius: 16
    color: checked ? Theme.primary : Theme.containerHighest
    border { width: checked ? 0 : 2; color: Theme.outline }
    Behavior on color { ColorAnimation { duration: Theme.fast } }
    Accessible.role: Accessible.CheckBox
    Accessible.checked: checked
    Rectangle {
        property real d: area.pressed ? 28 : root.checked ? 24 : 16
        width: d; height: d; radius: d / 2
        y: 16 - d / 2
        x: (root.checked ? 36 : 16) - d / 2
        color: root.checked ? Theme.primaryInk : Theme.outline
        Behavior on x { NumberAnimation { duration: Theme.fast; easing.type: Easing.OutCubic } }
        Behavior on d { NumberAnimation { duration: Theme.fast } }
        MIcon { anchors.centerIn: parent; visible: root.checked; name: "check"; size: 16; color: Theme.primary }
    }
    MouseArea { id: area; anchors.fill: parent; onClicked: root.toggled(!root.checked) }
}

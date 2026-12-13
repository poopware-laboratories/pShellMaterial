import QtQuick
Pressable {
    id: root
    property string icon
    property real iconSize: 24
    ink: Theme.textDim
    implicitWidth: 48; implicitHeight: 48
    Accessible.name: icon
    MIcon { anchors.centerIn: parent; name: root.icon; size: root.iconSize; color: root.ink }
}

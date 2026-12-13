import QtQuick
// Titled group of rows with Material 3 Expressive outer corners.
Column {
    id: root
    property string title
    default property alias rows: group.data
    width: parent ? parent.width : 0
    spacing: 8
    Label { x: 18; text: root.title; visible: text !== ""; strong: true; color: Theme.primary }
    Column {
        id: group
        width: parent.width
        spacing: 2
        function shape() {
            const v = []
            for (let i = 0; i < children.length; i++)
                if (children[i].visible && children[i].topLeftRadius !== undefined) v.push(children[i])
            v.forEach((r, i) => {
                r.topLeftRadius = r.topRightRadius = i === 0 ? 20 : 4
                r.bottomLeftRadius = r.bottomRightRadius = i === v.length - 1 ? 20 : 4
            })
        }
        onChildrenChanged: Qt.callLater(shape)
        Component.onCompleted: shape()
    }
}

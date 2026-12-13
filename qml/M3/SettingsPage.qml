import QtQuick
// Scrolling column used by every Settings page.
Flickable {
    id: root
    default property alias sections: col.data
    property string title
    anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
    contentHeight: col.height + 40
    Column { id: col; width: root.width; spacing: 24 }
}

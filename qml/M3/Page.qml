import QtQuick
// Base of every bundled app: insets, large title, scrollable or free content.
Rectangle {
    id: root
    property string title
    property bool canGoBack: false
    property real topInset: 0
    property real bottomInset: 0
    property alias actions: actionRow.data
    default property alias content: body.data
    signal backRequested()
    // Return true when the app handled "back" itself.
    function back() { if (canGoBack) { backRequested(); return true } return false }
    color: Theme.surface

    Item {
        id: bar
        y: root.topInset
        width: parent.width; height: 64
        IconButton { id: backButton; x: 4; anchors.verticalCenter: parent.verticalCenter; visible: root.canGoBack; icon: "arrow_back"; onClicked: root.back() }
        Label {
            anchors { left: parent.left; leftMargin: root.canGoBack ? 56 : 24; right: actionRow.left; verticalCenter: parent.verticalCenter }
            text: root.title; size: 24
        }
        Row { id: actionRow; anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter } }
    }
    Item {
        id: body
        anchors { top: bar.bottom; left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: root.bottomInset }
        clip: true
    }
}

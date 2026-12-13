import QtQuick
// Container with a Material state layer; corners tighten while pressed.
Rectangle {
    id: root
    property color ink: Theme.text
    property real corner: height / 2
    property real pressedCorner: corner
    property alias pressed: area.pressed
    property alias area: area
    signal clicked()
    signal held()
    color: "transparent"
    radius: area.pressed ? pressedCorner : corner
    Behavior on radius { NumberAnimation { duration: Theme.fx ? Theme.medium : Theme.fast; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springyFast } }
    property bool available: true     // dims; "enabled" is also false in background windows
    opacity: available ? 1 : 0.4
    Accessible.role: Accessible.Button
    Accessible.onPressAction: root.clicked()

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: root.ink
        opacity: area.pressed ? 0.12 : area.containsMouse ? 0.06 : 0
        Behavior on opacity { NumberAnimation { duration: Theme.fast } }
    }
    MouseArea {
        id: area
        anchors.fill: parent
        enabled: root.available
        hoverEnabled: Backend.hover
        onClicked: root.clicked()
        onPressAndHold: root.held()
    }
}

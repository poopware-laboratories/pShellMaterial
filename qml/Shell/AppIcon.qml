import QtQuick
import M3
Item {
    id: root
    property var app
    property color ink: Theme.text
    property bool showLabel: Theme.cfg.labels
    property real iconSize: Theme.cfg.iconSize
    readonly property bool themed: Theme.cfg.themedIcons && !(app && app.always)
    readonly property bool picture: !themed && !!(app && app.image)
    signal launch(rect origin)
    signal menu(real cx, real top)
    // Hold, then move. Positions are in the window.
    property bool movable: false
    readonly property bool moving: area.moving
    signal moved(real x, real y)
    signal dropped(real x, real y, bool cancelled)
    implicitWidth: 80
    implicitHeight: showLabel ? iconSize + 28 : iconSize
    Accessible.role: Accessible.Button
    Accessible.name: app ? app.name : ""

    Item {
        id: plate
        width: root.iconSize; height: width
        anchors.horizontalCenter: parent.horizontalCenter
        scale: area.pressed ? 0.9 : 1
        Behavior on scale { NumberAnimation { duration: area.pressed ? Theme.fast : Theme.fx ? Theme.medium : Theme.fast; easing.type: Easing.BezierSpline; easing.bezierCurve: area.pressed ? Theme.emphasized : Theme.springyFast } }
        IconPlate {
            anchors.fill: parent
            visible: !root.picture
            color: root.themed ? (Theme.dark ? Theme.secondaryContainer : Theme.primaryContainer) : root.app && root.app.shownColor || "transparent"
            MIcon {
                anchors.centerIn: parent
                name: root.app ? root.app.shownGlyph : ""
                size: root.iconSize * 0.5
                color: root.themed ? (Theme.dark ? Theme.secondaryContainerInk : Theme.primaryContainerInk) : "white"
            }
        }
        Image {
            anchors.fill: parent
            visible: root.picture
            source: root.picture ? root.app.image : ""
            sourceSize: Qt.size(Math.ceil(root.iconSize * Screen.devicePixelRatio), Math.ceil(root.iconSize * Screen.devicePixelRatio))
        }
    }
    Label {
        visible: root.showLabel
        anchors { top: plate.bottom; topMargin: 6; horizontalCenter: parent.horizontalCenter }
        width: parent.width - 4
        horizontalAlignment: Text.AlignHCenter
        text: root.app ? root.app.name : ""
        size: 12
        color: root.ink
    }
    MouseArea {
        id: area
        property bool held: false
        property bool moving: false
        property point from
        anchors.fill: parent
        preventStealing: held
        onPressed: { held = false; moving = false }
        onPositionChanged: e => {
            if (!held || !root.movable) return
            const p = mapToItem(null, e.x, e.y)
            if (!moving && Math.hypot(p.x - from.x, p.y - from.y) > 14) moving = true
            if (moving) root.moved(p.x, p.y)
        }
        onReleased: e => { const was = moving, p = mapToItem(null, e.x, e.y); held = false; moving = false; if (was) root.dropped(p.x, p.y, false) }
        onCanceled: { const was = moving; held = false; moving = false; if (was) root.dropped(0, 0, true) }
        onClicked: root.launch(plate.mapToItem(null, 0, 0, plate.width, plate.height))
        onPressAndHold: e => { held = true; from = mapToItem(null, e.x, e.y); const p = plate.mapToItem(null, plate.width / 2, 0); root.menu(p.x, p.y) }
    }
}

import QtQuick
import M3
// Adding and removing fingerprints.
Section {
    id: root
    title: "Fingerprint"
    property string note: ""
    property real progress: -1
    Connections {
        target: Lock
        function onEnrolled(p, done, hint) { root.progress = done ? -1 : p; root.note = p === 1 ? "Fingerprint added" : hint }
    }
    ListRow {
        icon: "fingerprint"
        available: Lock.hasReader && Lock.secure
        title: root.progress >= 0 ? "Touch the sensor, lift, and touch again" : "Add a fingerprint"
        subtitle: !Lock.hasReader ? "No fingerprint reader found" : !Lock.secure ? "Set a PIN or password first" : Lock.fingers === 0 ? "None added" : Lock.fingers === 1 ? "1 added" : Lock.fingers + " added"
        onClicked: if (root.progress < 0) { root.progress = 0; root.note = ""; Lock.enroll(["right-index-finger", "left-index-finger", "right-thumb", "left-thumb", "right-middle-finger"][Math.min(4, Lock.fingers)]) }
    }
    Rectangle {
        visible: root.progress >= 0
        width: parent.width; height: 40; color: Theme.containerLow
        Rectangle { x: 18; width: parent.width - 36; height: 8; radius: 4; anchors.verticalCenter: parent.verticalCenter; color: Theme.secondaryContainer
            Rectangle { width: parent.width * Math.max(0, root.progress); height: 8; radius: 4; color: Theme.primary; Behavior on width { NumberAnimation { duration: Theme.medium; easing.type: Easing.BezierSpline; easing.bezierCurve: Theme.springy } } } }
    }
    Rectangle { visible: root.note !== ""; width: parent.width; height: 48; color: Theme.containerLow; Label { x: 18; width: parent.width - 36; anchors.verticalCenter: parent.verticalCenter; text: root.note; color: Theme.primary } }
    ListRow { visible: Lock.fingers > 0; icon: "delete"; title: "Remove all fingerprints"; onClicked: Lock.forgetFingers() }
    ToggleRow { key: "fpSpot"; icon: "smartphone"; title: "The sensor is under the screen"; subtitle: "Shows a bright spot where to touch" }
    SliderRow { visible: Theme.cfg.fpSpot; key: "fpSpotY"; title: "Height of the spot"; from: 0.5; to: 0.95; step: 0.005; live: true; format: v => Math.round(v * 100) + "%" }
}

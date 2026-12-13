import QtQuick
import M3
import "../Apps/settings/parts"
Column {
    id: root
    property bool choosing: false
    readonly property var head: choosing ? { icon: "language", title: "Language", about: "For dates and apps. " + Backend.brandName + " itself is only in English so far." } : null
    spacing: 16
    function back() { if (!choosing) return false; choosing = false; return true }
    Pressable {
        visible: !root.choosing && Backend.languages.length > 1
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(parent.width, row.width + 48); height: 56; pressedCorner: 14
        color: Theme.containerHigh
        Accessible.name: "Language: " + Backend.languageName
        onClicked: root.choosing = true
        Row {
            id: row
            anchors.centerIn: parent; spacing: 12
            MIcon { name: "language"; color: Theme.textDim }
            Label { anchors.verticalCenter: parent.verticalCenter; text: Backend.languageName; size: 16 }
            MIcon { name: "expand_more"; color: Theme.textDim }
        }
    }
    Loader { width: parent.width; active: root.choosing; visible: active; sourceComponent: Languages { onPicked: root.choosing = false } }
}

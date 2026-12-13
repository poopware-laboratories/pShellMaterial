import QtQuick
import M3
import "../../Shell"
SettingsPage {
    id: root
    property bool sure: false
    Component.onCompleted: Backend.loadDevice()
    Timer { interval: 30000; repeat: true; running: true; onTriggered: Backend.loadDevice() }
    Item {
        width: parent.width; height: 256
        Item {
            id: badge
            width: 160; height: 160; anchors.horizontalCenter: parent.horizontalCenter
            Image { id: logo; anchors { fill: parent; margins: 12 } source: Backend.distroLogo; sourceSize: Qt.size(408, 408); fillMode: Image.PreserveAspectFit; visible: status === Image.Ready }
            Cookie { anchors.fill: parent; visible: !logo.visible; lobes: 12; depth: 0.05; color: Theme.primaryContainer; Label { anchors.centerIn: parent; text: Backend.distroName.slice(0, 1).toUpperCase(); size: 72; color: Theme.primaryContainerInk } }
        }
        Label { id: name; anchors { top: badge.bottom; topMargin: 14; horizontalCenter: parent.horizontalCenter } width: Math.min(implicitWidth, parent.width); text: Backend.deviceModel; size: 26 }
        Row {
            anchors { top: name.bottom; topMargin: 4; horizontalCenter: parent.horizontalCenter }
            spacing: 8
            Image { width: 28; height: 28; source: Qt.resolvedUrl("../../logos/" + Backend.deviceForm + ".svg"); sourceSize: Qt.size(84, 84) }
            Label { anchors.verticalCenter: parent.verticalCenter; text: Backend.brandName + " " + Backend.version + (Backend.preview ? " · desktop preview" : ""); color: Theme.textDim }
        }
    }
    Repeater {
        model: Backend.about
        Section {
            id: group
            required property var modelData
            title: modelData.title
            Repeater {
                model: group.modelData.rows
                Rectangle {
                    id: fact
                    required property var modelData
                    property bool shown: !modelData["private"]
                    width: parent.width; height: Math.max(56, value.implicitHeight + 24); radius: 4
                    color: Theme.containerLow
                    Label { x: 18; anchors.verticalCenter: parent.verticalCenter; width: parent.width * 0.42; wrapMode: Text.Wrap; text: fact.modelData.name; size: 15 }
                    Label {
                        id: value
                        anchors { right: parent.right; rightMargin: 18; verticalCenter: parent.verticalCenter }
                        width: parent.width * 0.5; horizontalAlignment: Text.AlignRight; wrapMode: Text.WrapAnywhere; elide: Text.ElideNone
                        text: fact.shown ? fact.modelData.value : "Tap to show"
                        color: fact.shown ? Theme.textDim : Theme.primary
                    }
                    MouseArea { anchors.fill: parent; enabled: fact.modelData["private"]; onClicked: fact.shown = !fact.shown }
                }
            }
        }
    }
    Section {
        title: "Start over"
        ListRow { icon: "restart_alt"; title: "Run the setup again"; subtitle: "Goes through the first-start steps. Nothing is lost."; onClicked: Backend.set("setupDone", false) }
        ListRow {
            icon: "replay"; title: root.sure ? "Tap again to reset every setting" : "Reset settings"; subtitle: "Colours, layout and icons. Notes and files stay."
            onClicked: { if (root.sure) Backend.resetSettings(); root.sure = !root.sure }
        }
    }
}

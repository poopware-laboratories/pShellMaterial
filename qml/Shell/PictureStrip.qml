import QtQuick
import Qt.labs.folderlistmodel
import M3
// The Pictures folder as a row to choose from.
Section {
    id: root
    signal picked(url file)
    title: pictures.count > 0 ? "Your pictures" : ""
    ListView {
        width: parent.width; height: pictures.count > 0 ? 168 : 0
        orientation: ListView.Horizontal; spacing: 8; clip: true
        model: FolderListModel { id: pictures; folder: Backend.picturesUrl; showDirs: false; nameFilters: ["*.jpg", "*.jpeg", "*.png", "*.webp"] }
        delegate: Rectangle {
            id: thumb
            required property url fileUrl
            width: 96; height: 168; clip: true
            color: Theme.containerHigh
            Image { anchors.fill: parent; source: thumb.fileUrl; sourceSize.height: 336; fillMode: Image.PreserveAspectCrop; asynchronous: true }
            MouseArea { anchors.fill: parent; onClicked: root.picked(thumb.fileUrl) }
        }
    }
}

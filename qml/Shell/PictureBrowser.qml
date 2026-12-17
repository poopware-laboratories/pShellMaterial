import QtQuick
import Qt.labs.folderlistmodel
import M3
// Walk the folders and choose a picture. Closed, it is one row.
Section {
    id: root
    signal picked(url file)
    property bool open: false
    property url folder: Backend.homeUrl
    readonly property bool atRoot: String(folder) === "file:///"
    function up() { const s = String(folder).replace(/\/[^\/]*\/?$/, ""); folder = s === "file://" ? "file:///" : s }
    ListRow {
        icon: root.open ? "close" : "folder"
        title: root.open ? decodeURIComponent(String(root.folder).slice(7)) : "Choose a picture"
        subtitle: root.open ? "Tap a picture to use it" : "From any folder, or a memory card"
        onClicked: root.open = !root.open
    }
    Rectangle {
        width: parent.width; height: 340; visible: root.open
        color: Theme.containerLow
        GridView {
            id: grid
            anchors { fill: parent; margins: 8 }
            clip: true
            cellWidth: Math.floor(width / Math.max(3, Math.floor(width / 128))); cellHeight: 112
            model: FolderListModel {
                id: files
                folder: root.open ? root.folder : ""
                showDirsFirst: true; showDotAndDotDot: false; caseSensitive: false
                nameFilters: ["*.jpg", "*.jpeg", "*.png", "*.webp"]
            }
            header: ListRow {
                width: grid.width; visible: !root.atRoot; height: visible ? implicitHeight : 0
                icon: "arrow_back"; title: "Up one folder"
                onClicked: root.up()
            }
            delegate: Pressable {
                id: entry
                required property string fileName
                required property url fileUrl
                required property bool fileIsDir
                width: grid.cellWidth - 6; height: grid.cellHeight - 6; corner: 14
                color: Theme.containerHigh
                Accessible.name: fileName
                onClicked: fileIsDir ? root.folder = fileUrl : root.picked(fileUrl)
                Image {
                    anchors { fill: parent; margins: 6; bottomMargin: 26 }
                    visible: !entry.fileIsDir
                    source: entry.fileIsDir ? "" : entry.fileUrl
                    sourceSize.height: 160; fillMode: Image.PreserveAspectCrop; asynchronous: true
                }
                MIcon { visible: entry.fileIsDir; anchors { horizontalCenter: parent.horizontalCenter; top: parent.top; topMargin: 26 } name: "folder"; size: 34; color: Theme.primary }
                Label { anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 6 } horizontalAlignment: Text.AlignHCenter; text: entry.fileName; size: 12; color: Theme.textDim }
            }
        }
        Label { anchors.centerIn: parent; visible: files.status === FolderListModel.Ready && files.count === 0; text: "No pictures or folders here"; size: 14; color: Theme.textDim }
    }
}

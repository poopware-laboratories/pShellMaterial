import QtQuick
import Qt.labs.folderlistmodel
import M3
Page {
    id: root
    readonly property url home: Backend.homeUrl
    title: model.folder == home ? "Files" : decodeURIComponent(String(model.folder).split("/").pop())
    canGoBack: String(model.folder) !== String(home)
    onBackRequested: model.folder = model.parentFolder
    function size(b) { const u = ["B", "kB", "MB", "GB"]; let i = 0; while (b >= 1000 && i < 3) { b /= 1000; i++ } return (i ? b.toFixed(1) : b) + " " + u[i] }
    FolderListModel { id: model; folder: root.home; showDirsFirst: true; sortField: FolderListModel.Name; caseSensitive: false }
    ListView {
        id: list
        anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
        model: model
        spacing: 2
        bottomMargin: 20
        delegate: ListRow {
            required property string fileName
            required property url fileUrl
            required property bool fileIsDir
            required property double fileSize
            required property date fileModified
            required property int index
            width: list.width
            topLeftRadius: index === 0 ? 20 : 4; topRightRadius: topLeftRadius
            bottomLeftRadius: index === list.count - 1 ? 20 : 4; bottomRightRadius: bottomLeftRadius
            icon: fileIsDir ? "folder" : /\.(png|jpe?g|webp|gif|svg)$/i.test(fileName) ? "image" : /\.(mp3|ogg|flac|opus|m4a)$/i.test(fileName) ? "music_note" : "draft"
            title: fileName
            subtitle: (fileIsDir ? "" : root.size(fileSize) + " · ") + fileModified.toLocaleDateString(Qt.locale(), "d MMM yyyy")
            onClicked: if (fileIsDir) model.folder = fileUrl; else Qt.openUrlExternally(fileUrl)
        }
    }
    Label { anchors.centerIn: parent; visible: list.count === 0; text: "This folder is empty"; size: 16; color: Theme.textDim }
}

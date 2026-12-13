import QtQuick
import Qt.labs.folderlistmodel
import M3
import "../M3/Icons.js" as Icons
// Choose an app's icon: a Material glyph and colour, or any image.
Item {
    id: root
    property string appId
    readonly property var app: { Backend.apps; return appId ? Backend.app(appId) : null }
    property bool shown: false
    property bool pictures: false
    property string tint: "#1a73e8"
    function open(id) { appId = id; pictures = false; tint = app && app.shownColor || "#1a73e8"; shown = true }
    anchors.fill: parent
    visible: sheet.y < height
    enabled: shown
    Rectangle { anchors.fill: parent; color: "black"; opacity: root.shown ? 0.45 : 0; Behavior on opacity { NumberAnimation { duration: Theme.medium } } }
    MouseArea { anchors.fill: parent; onClicked: root.shown = false }

    Rectangle {
        id: sheet
        width: parent.width; height: Math.min(parent.height - 80, 640)
        y: root.shown ? parent.height - height : parent.height
        Behavior on y { NumberAnimation { duration: Theme.medium; easing.type: Easing.OutCubic } }
        topLeftRadius: 28; topRightRadius: 28
        color: Theme.containerLow
        MouseArea { anchors.fill: parent }
        Row {
            x: 24; y: 24; spacing: 16
            AppIcon { width: 56; iconSize: 56; showLabel: false; app: root.app; enabled: false }
            Column {
                anchors.verticalCenter: parent.verticalCenter
                Label { text: root.app ? root.app.name : ""; size: 20 }
                Label { text: Theme.cfg.themedIcons && !(root.app && root.app.always) ? "Themed icons are on, so colours follow your theme" : root.app && root.app.custom ? "Custom icon" : "Original icon"; size: 13; color: Theme.textDim }
            }
        }
        Row {
            x: 24; y: 100; spacing: 8
            Chip { text: "Material icons"; selected: !root.pictures; onClicked: root.pictures = false }
            Chip { text: "Images"; selected: root.pictures; onClicked: root.pictures = true }
        }
        Item {
            anchors { fill: parent; topMargin: 156; bottomMargin: 92; leftMargin: 20; rightMargin: 20 }
            visible: !root.pictures
            Row {
                id: tints
                spacing: 10
                Repeater {
                    model: ["#1a73e8", "#3f51b5", "#8e24aa", "#d81b60", "#c5221f", "#e37400", "#3c7d3f", "#00796b", "#5f6368"]
                    Rectangle {
                        required property string modelData
                        width: (tints.parent.width - 80) / 9; height: width; radius: root.tint === modelData ? 10 : width / 2
                        color: modelData
                        MouseArea { anchors.fill: parent; onClicked: { root.tint = parent.modelData; if (root.app && !root.app.always) Backend.setGlyphIcon(root.appId, root.app.shownGlyph, root.tint) } }
                    }
                }
            }
            GridView {
                anchors { fill: parent; topMargin: 56 }
                clip: true
                cellWidth: width / 6; cellHeight: cellWidth
                model: Object.keys(Icons.paths).filter(n => !["arrow_back", "chevron_right", "signal_off", "signal_cellular_4_bar"].includes(n))
                delegate: IconButton {
                    required property string modelData
                    width: GridView.view.cellWidth; height: width
                    icon: modelData
                    color: root.app && !root.app.always && root.app.shownGlyph === modelData ? Theme.secondaryContainer : "transparent"
                    onClicked: Backend.setGlyphIcon(root.appId, modelData, root.tint)
                }
            }
        }
        Item {
            anchors { fill: parent; topMargin: 156; bottomMargin: 92; leftMargin: 20; rightMargin: 20 }
            visible: root.pictures
            FolderListModel { id: gallery; folder: Backend.picturesUrl; showDirs: false; nameFilters: ["*.png", "*.svg", "*.webp", "*.jpg", "*.jpeg"] }
            Label { id: hint; width: parent.width; wrapMode: Text.Wrap; size: 13; color: Theme.textDim; text: "From your Pictures and the icons folder. A file named after the app, like “" + root.appId + ".png”, is used automatically." }
            GridView {
                anchors { fill: parent; topMargin: hint.height + 12 }
                clip: true
                cellWidth: width / 4; cellHeight: cellWidth
                model: { const v = Backend.iconFiles.slice(); for (let i = 0; i < gallery.count; i++) v.push(String(gallery.get(i, "fileUrl"))); return v }
                delegate: Item {
                    id: cell
                    required property string modelData
                    width: GridView.view.cellWidth; height: width
                    Rectangle { anchors { fill: parent; margins: 4 } radius: 12; color: Theme.containerHigh }
                    Image { anchors { fill: parent; margins: 10 } source: cell.modelData; sourceSize: Qt.size(160, 160); fillMode: Image.PreserveAspectFit; asynchronous: true }
                    MouseArea { anchors.fill: parent; onClicked: Backend.setImageIcon(root.appId, cell.modelData) }
                }
            }
        }
        Row {
            anchors { right: parent.right; rightMargin: 24; bottom: parent.bottom; bottomMargin: 32 }
            spacing: 8
            MButton { text: "Use original"; filled: false; visible: !!(root.app && Theme.cfg.icons[root.appId]); onClicked: Backend.clearIcon(root.appId) }
            MButton { text: "Done"; onClicked: root.shown = false }
        }
    }
}

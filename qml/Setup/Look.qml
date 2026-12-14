import QtQuick
import M3
import "../Shell"
import "../Apps/settings/parts"
Column {
    id: root
    spacing: 24
    Row {
        width: parent.width; spacing: 8
        Repeater {
            model: [[false, "Light", "light_mode"], [true, "Dark", "dark_mode"]]
            PickCard { required property var modelData; width: (root.width - 8) / 2; height: 104; text: modelData[1]; icon: modelData[2]; selected: Theme.dark === modelData[0]; onClicked: Backend.set("dark", modelData[0]) }
        }
    }
    Section { title: "Accent"; Accents {} }
    Section { title: "Wallpaper"; Wallpapers {} }
    PictureStrip { onPicked: url => Backend.useImage(url) }
    PictureBrowser { onPicked: url => Backend.useImage(url) }
}

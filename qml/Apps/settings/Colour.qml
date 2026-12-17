import QtQuick
import M3
import "../../Shell"
import "parts"
SettingsPage {
    id: root
    Section {
        title: "Accent"
        Accents {}
        Rectangle {
            width: parent.width; height: 76; color: Theme.containerLow
            Label { x: 18; y: 10; text: "Any colour"; size: 13; color: Theme.textDim }
            Rectangle {
                id: rainbow
                x: 18; y: 34; width: parent.width - 140; height: 28; radius: 14
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: "#e53935" } GradientStop { position: 0.17; color: "#d4b106" }
                    GradientStop { position: 0.33; color: "#43a047" } GradientStop { position: 0.5; color: "#00acc1" }
                    GradientStop { position: 0.67; color: "#3949ab" } GradientStop { position: 0.83; color: "#c2185b" } GradientStop { position: 1; color: "#e53935" }
                }
                MouseArea {
                    anchors.fill: parent; preventStealing: true
                    function pick(x) { Backend.set("seed", String(Qt.hsva(Math.max(0, Math.min(0.999, x / width)), 0.75, 0.75, 1))) }
                    onPressed: e => pick(e.x)
                    onReleased: e => pick(e.x)
                }
            }
            Rectangle {
                anchors { right: parent.right; rightMargin: 18 } y: 30; width: 92; height: 36; radius: 12
                color: Theme.containerHighest
                border { width: hex.activeFocus ? 2 : 0; color: hex.acceptableInput ? Theme.primary : Theme.error }
                TextInput {
                    id: hex
                    anchors.centerIn: parent
                    text: Theme.cfg.seed
                    color: Theme.text; selectionColor: Theme.primary
                    font { family: Theme.font; pixelSize: 15 }
                    validator: RegularExpressionValidator { regularExpression: /#[0-9a-fA-F]{6}/ }
                    onAccepted: { Backend.set("seed", text.toLowerCase()); focus = false; text = Qt.binding(() => Theme.cfg.seed) }
                }
            }
        }
        ChoiceRow { key: "style"; title: "Style"; options: [["tonal", "Tonal"], ["vibrant", "Vibrant"], ["expressive", "Expressive"], ["neutral", "Neutral"], ["mono", "Monochrome"]] }
        ToggleRow { key: "dark"; icon: "dark_mode"; title: "Dark theme" }
        ToggleRow { key: "themeApps"; icon: "apps"; title: "Theme other apps"; subtitle: "GTK and Qt apps, from their next start" }
    }
    Section { title: "Wallpaper"; Wallpapers {} }
    PictureStrip { onPicked: url => Backend.useImage(url) }
    PictureBrowser { onPicked: url => Backend.useImage(url) }
}

import QtQuick
import M3
import "../../Shell/Tiles.js" as Tiles
SettingsPage {
    Section {
        title: "Tiles"
        Repeater {
            model: Tiles.all.filter(t => !t.needs || Backend[t.needs])
            ListRow {
                id: row
                required property var modelData
                readonly property bool on: Theme.cfg.tiles.includes(modelData.key)
                function flip() { const t = Theme.cfg.tiles.filter(k => k !== modelData.key); Backend.set("tiles", on ? t : t.concat([modelData.key])) }
                icon: modelData.icon; title: modelData.name
                onClicked: flip()
                MSwitch { checked: row.on; onToggled: row.flip() }
            }
        }
    }
}

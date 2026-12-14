import QtQuick
import M3
SettingsPage {
    Component.onCompleted: Power.refreshVolume()
    Section {
        title: "Volume"
        visible: Power.volume >= 0
        Rectangle { width: parent.width; height: 76; color: Theme.containerLow; MSlider {
            id: volume
            property real draft: -1
            x: 18; y: 14; width: parent.width - 36
            icon: value === 0 ? "volume_off" : "volume_up"
            value: draft >= 0 ? draft : Power.muted ? 0 : Math.max(0, Power.volume)
            // Never spawn two wpctl processes per motion event.
            onMoved: v => draft = v
            onReleased: { if (draft >= 0) Power.setVolume(draft); draft = -1 }
        } }
    }
    Section {
        title: "Sounds"
        visible: Power.soundThemes.length > 0
        ToggleRow { key: "sounds"; icon: "music_note"; title: "Play sounds"; subtitle: "Notifications, timers, calls, the charger and volume. Quiet while Do not disturb is on." }
        Rectangle {
            width: parent.width; height: col.height + 28; color: Theme.containerLow
            visible: Power.soundThemes.length > 1 && Theme.cfg.sounds
            Column {
                id: col
                x: 18; y: 14; width: parent.width - 36; spacing: 10
                Label { text: "Sound set"; size: 16 }
                Flow {
                    width: parent.width; spacing: 8
                    Repeater {
                        model: Power.soundThemes
                        Chip { required property string modelData; text: modelData.charAt(0).toUpperCase() + modelData.slice(1); selected: (Theme.cfg.soundTheme || Power.soundThemes[0]) === modelData; onClicked: { Backend.set("soundTheme", modelData); Power.tryTheme(modelData) } }
                    }
                }
            }
        }
    }
    Section {
        ToggleRow { key: "headsUp"; icon: "notifications"; title: "Pop up on screen" }
        ToggleRow { key: "dnd"; icon: "do_not_disturb_on"; title: "Do not disturb"; subtitle: "Only urgent notifications pop up" }
        ToggleRow { key: "showNotifIcons"; icon: "smartphone"; title: "Icons in the status bar" }
        ListRow {
            id: test
            property bool failed: false
            icon: "chat"; title: "Send a test notification"; subtitle: failed ? "The notification service is not running" : ""
            onClicked: failed = !Backend.notify("settings", "Test notification", "This is how notifications look.")
        }
    }
    Section {
        title: "Allow notifications from"
        visible: Theme.cfg.notifiers.length > 0
        Repeater {
            model: Theme.cfg.notifiers
            ListRow {
                id: row
                required property string modelData
                readonly property bool on: !Theme.cfg.muted.includes(modelData)
                function flip() { const m = Theme.cfg.muted.filter(x => x !== modelData); Backend.set("muted", on ? m.concat([modelData]) : m) }
                title: modelData
                onClicked: flip()
                MSwitch { checked: row.on; onToggled: row.flip() }
            }
        }
    }
}

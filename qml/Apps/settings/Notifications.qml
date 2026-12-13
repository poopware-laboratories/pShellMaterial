import QtQuick
import M3
SettingsPage {
    Section {
        title: "Volume"
        visible: Power.volume >= 0
        Rectangle { width: parent.width; height: 76; color: Theme.containerLow; MSlider { x: 18; y: 14; width: parent.width - 36; icon: Power.muted ? "volume_off" : "volume_up"; value: Power.muted ? 0 : Math.max(0, Power.volume); onMoved: v => Power.setVolume(v) } }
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

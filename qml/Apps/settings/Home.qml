import QtQuick
import M3
import "../../Shell"
SettingsPage {
    Section {
        title: "Layout"
        SliderRow { key: "columns"; title: "Columns"; from: 3; to: 6; step: 1 }
        SliderRow { key: "rows"; title: "Rows"; from: 3; to: 7; step: 1 }
        SliderRow { key: "drawerColumns"; title: "Columns in the app drawer"; from: 3; to: 7; step: 1 }
        ToggleRow { key: "labels"; icon: "notes"; title: "App names" }
        ToggleRow { key: "showGlance"; icon: "schedule"; title: "Day and date" }
        ToggleRow { key: "showSearch"; icon: "search"; title: "Search bar" }
    }
    Section {
        title: "Tablet and desktop"
        ChoiceRow { key: "desktop"; title: "Taskbar layout"; subtitle: "Automatic uses it on tablets and monitors"; options: [["auto", "Automatic"], ["on", "Always"], ["off", "Never"]] }
        ChoiceRow { key: "windowMode"; title: "Apps open"; subtitle: "Automatic floats them on screens wide enough for two"; options: [["auto", "Automatic"], ["full", "Full size"], ["float", "Floating"]] }
    }
    component PinRow: ListRow {
        id: row
        property var app
        property string where
        readonly property bool on: Theme.cfg[where].includes(app.id)
        readonly property bool full: where === "dock" && !on && Backend.dock.length >= 6
        title: app.name
        available: !full
        onClicked: Backend.setPinned(where, app.id, !on)
        MSwitch { checked: row.on; enabled: !row.full; onToggled: v => Backend.setPinned(row.where, row.app.id, v) }
    }
    Section { title: "Dock, up to six"; Repeater { model: Backend.apps; PinRow { required property var modelData; app: modelData; where: "dock" } } }
    Section { title: "On the home screen"; Repeater { model: Backend.apps; PinRow { required property var modelData; app: modelData; where: "home" } } }
}

import QtQuick
import M3
SettingsPage {
    Section {
        title: "Version"
        ListRow { icon: "terminal"; title: Term.version ? "Terminal " + Term.version : "Not installed"; subtitle: !Term.version || Term.managed ? "Built on Poopterm" : "Built on Poopterm. The system installed it and also updates it." }
        ListRow {
            visible: Term.latest !== ""
            icon: "system_update"
            title: Term.available ? "Version " + Term.latest + " is available" : "You have the newest version"
            subtitle: !Term.available ? "" : Backend.preview ? "Installing only works on the phone" : Term.how === "package" ? "Ready-made package, checked against its checksum" : Term.how === "source" ? "Built on this device, which takes a few minutes" : "No package for this processor. Install git, a C compiler and Rust to build it here."
        }
        Rectangle {
            width: parent.width; height: 68; color: Theme.containerLow
            Row {
                anchors { left: parent.left; leftMargin: 18; verticalCenter: parent.verticalCenter } spacing: 8
                MButton { text: Term.busy ? "Working" : Term.available && Term.how ? (Term.managed ? "Update" : "Install") : "Check for updates"; available: !Term.busy && !(Backend.preview && Term.available); onClicked: Term.available && Term.how ? Term.install() : Term.check() }
                MButton { visible: Term.previous !== "" && !Term.busy; filled: false; text: "Back to " + Term.previous; onClicked: Term.rollback() }
            }
        }
    }
    Label { x: 18; width: parent.width - 36; wrapMode: Text.Wrap; visible: Term.status !== ""; text: Term.status; color: Theme.primary }
    Section {
        title: "Look"
        SliderRow { key: "termSize"; title: "Text size"; from: 9; to: 24; step: 0.5; format: v => v.toFixed(v % 1 ? 1 : 0) }
        ToggleRow { key: "termColors"; icon: "palette"; title: "Follow your colours"; subtitle: "Uses your accent and dark theme" }
        ToggleRow { key: "termKeys"; icon: "keyboard"; title: "Extra keys"; subtitle: "Esc, Tab, Ctrl, Alt and arrows above the keyboard" }
    }
    Section {
        title: "Updates"
        ToggleRow { key: "termAuto"; icon: "system_update"; title: "Update by itself"; subtitle: "Looks once a day. Off only tells you about new versions." }
    }
}

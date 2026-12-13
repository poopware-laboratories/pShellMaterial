import QtQuick
import M3
// The languages installed on the system.
Section {
    id: root
    signal picked()
    ListRow { title: "Same as the system"; onClicked: { Backend.set("language", ""); root.picked() } MIcon { visible: Theme.cfg.language === ""; name: "check"; color: Theme.primary } }
    Repeater {
        model: Backend.languages
        ListRow { required property var modelData; title: modelData.name; onClicked: { Backend.set("language", modelData.id); root.picked() } MIcon { visible: Theme.cfg.language === modelData.id; name: "check"; color: Theme.primary } }
    }
}

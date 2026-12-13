import QtQuick
// A switch bound to one setting.
ListRow {
    id: root
    property string key
    onClicked: Backend.set(key, !Theme.cfg[key])
    MSwitch { checked: Theme.cfg[root.key]; onToggled: on => Backend.set(root.key, on) }
}

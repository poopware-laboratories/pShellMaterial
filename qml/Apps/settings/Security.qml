import QtQuick
import M3
import "parts"
SettingsPage {
    Unlock {}
    Fingers {}
    Section {
        title: "Lock screen"
        ToggleRow { key: "lockOnStart"; icon: "lock"; title: "Show it even without a PIN"; subtitle: "When the shell starts and the screen turns off" }
        ToggleRow { key: "lockNotes"; icon: "notifications"; title: "Show what notifications say"; subtitle: "Off only says which app sent one" }
    }
    Label { x: 18; width: parent.width - 36; wrapMode: Text.Wrap; size: 13; color: Theme.textDim; text: "After a restart, and after five unknown fingers, the PIN or password is needed. Five wrong tries start a wait that doubles each time." }
}

import QtQuick
import M3
import "parts"
SettingsPage {
    Languages { title: "Language" }
    Label { x: 18; width: parent.width - 36; wrapMode: Text.Wrap; size: 13; color: Theme.textDim; text: "For dates, and for apps from their next start. " + Backend.brandName + " itself is only in English so far. More languages can be installed with your system's own tools." }
}

import QtQuick
import M3
// Digits for the lock screen, login screen and phone.
Grid {
    id: root
    property bool dialer: false
    property bool ready: true
    property real keyWidth: 88
    property real keyHeight: 72
    signal key(string k)
    signal erase()
    signal held(string k)
    columns: 3; spacing: 12
    readonly property var letters: ({ 2: "ABC", 3: "DEF", 4: "GHI", 5: "JKL", 6: "MNO", 7: "PQRS", 8: "TUV", 9: "WXYZ", 0: "+" })
    Repeater {
        model: root.dialer ? ["1", "2", "3", "4", "5", "6", "7", "8", "9", "*", "0", "#"] : ["1", "2", "3", "4", "5", "6", "7", "8", "9", "erase", "0", ""]
        Pressable {
            id: k
            required property string modelData
            width: root.keyWidth; height: root.keyHeight
            corner: height / 2; pressedCorner: 18
            visible: true
            opacity: modelData === "" ? 0 : available ? 1 : 0.4
            available: root.ready && modelData !== ""
            color: modelData === "erase" ? "transparent" : Theme.glass(Theme.containerHighest, 0.7)
            Accessible.name: modelData
            onClicked: modelData === "erase" ? root.erase() : root.key(modelData)
            onHeld: root.held(modelData)
            Label { anchors { horizontalCenter: parent.horizontalCenter; verticalCenter: parent.verticalCenter; verticalCenterOffset: hint.visible ? -7 : 0 } visible: k.modelData !== "erase"; text: k.modelData; size: 28 }
            Label { id: hint; anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 9 } visible: root.dialer && text !== ""; text: root.letters[k.modelData] || ""; size: 11; color: Theme.textDim }
            MIcon { anchors.centerIn: parent; visible: k.modelData === "erase"; name: "backspace"; color: Theme.textDim }
        }
    }
}

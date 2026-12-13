import QtQuick
import M3
Column {
    id: root
    spacing: 24
    property var shell
    readonly property string layout: Theme.cfg.desktop === "auto" ? "auto" : Theme.cfg.desktop === "off" ? "phone" : Theme.cfg.windowMode === "full" ? "tablet" : "desktop"
    Column {
        width: parent.width; spacing: 12
        Grid {
            width: parent.width; columns: width >= 440 ? 4 : 2; spacing: 8
            Repeater {
                model: [["auto", "Automatic", Backend.deviceForm, { desktop: "auto", windowMode: "auto" }], ["phone", "Phone", "phone", { desktop: "off", windowMode: "auto" }],
                        ["tablet", "Tablet", "tablet", { desktop: "on", windowMode: "full" }], ["desktop", "Desktop", "desktop", { desktop: "on", windowMode: "float" }]]
                PickCard { required property var modelData; width: (parent.width - (parent.columns - 1) * 8) / parent.columns; text: modelData[1]; picture: modelData[2]; selected: root.layout === modelData[0]; onClicked: Backend.setAll(modelData[3]) }
            }
        }
        Label {
            x: 18; width: parent.width - 36; wrapMode: Text.Wrap; color: Theme.textDim
            text: ({ auto: "Follows the size of the screen, also when you connect a monitor.", phone: "Apps fill the screen. Swipe up from the bottom to go home.",
                     tablet: "A taskbar at the bottom, and apps that fill the screen.", desktop: "A taskbar at the bottom, and apps in windows you can move." })[root.layout]
        }
    }
    Section {
        title: "Gestures"
        ChoiceRow { key: "backEdge"; title: "Swipe from the edge to go back"; options: [["both", "Both edges"], ["left", "Left"], ["right", "Right"], ["off", "Off"]] }
        ToggleRow { visible: !root.shell || !root.shell.wide; key: "pill"; icon: "smartphone"; title: "Show the navigation pill"; subtitle: "The gestures work either way" }
    }
}

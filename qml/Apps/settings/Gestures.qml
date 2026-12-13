import QtQuick
import M3
SettingsPage {
    Section {
        title: "Gestures"
        ChoiceRow { key: "backEdge"; title: "Swipe from the edge to go back"; options: [["both", "Both edges"], ["left", "Left"], ["right", "Right"], ["off", "Off"]] }
        ToggleRow { key: "pill"; icon: "smartphone"; title: "Show the navigation pill"; subtitle: "The gestures work either way" }
    }
}

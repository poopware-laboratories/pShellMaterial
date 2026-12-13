import QtQuick
import M3
import "../../Shell"
SettingsPage {
    id: root
    signal pickIcon(string id)
    Section {
        Rectangle {
            width: parent.width; height: 110; color: Theme.containerLow
            Row {
                anchors.centerIn: parent; spacing: 14
                Repeater { model: Backend.apps.slice(0, 4); AppIcon { required property var modelData; width: iconSize; app: modelData; showLabel: false; enabled: false } }
            }
        }
        ListRow { icon: "palette"; title: "Material icons"; subtitle: "One style in your colours"; onClicked: Backend.set("themedIcons", true); MIcon { visible: Theme.cfg.themedIcons; name: "check"; color: Theme.primary } }
        ListRow { icon: "apps"; title: "Original icons"; subtitle: "The icons apps come with"; onClicked: Backend.set("themedIcons", false); MIcon { visible: !Theme.cfg.themedIcons; name: "check"; color: Theme.primary } }
        ChoiceRow { key: "iconShape"; title: "Shape"; options: [["circle", "Circle"], ["squircle", "Squircle"], ["rounded", "Rounded"], ["square", "Square"], ["cookie", "Cookie"]] }
        SliderRow { key: "iconSize"; title: "Size"; from: 40; to: 76; step: 2; live: true }
        ToggleRow { key: "cropIcons"; icon: "image"; title: "Fit all icons to the shape"; subtitle: "Off shows pictures as they are" }
    }
    Section {
        title: "Icon packs"
        ChoiceRow {
            key: "iconPack"
            subtitle: "Put a folder or .zip of images named after apps into packs/ inside " + Backend.iconFolder
            options: [["", "None"]].concat(Backend.iconPacks.map(p => [p, p]))
        }
        ChoiceRow { key: "iconTheme"; title: "Linux icon theme"; visible: Backend.iconThemes.length > 0; options: [["", "System"]].concat(Backend.iconThemes.map(p => [p, p])) }
    }
    Section {
        title: "Change one app's icon"
        Repeater {
            model: Backend.apps
            ListRow {
                id: row
                required property var modelData
                title: modelData.name; subtitle: modelData.custom ? "Custom" : ""
                onClicked: root.pickIcon(modelData.id)
                AppIcon { width: 40; iconSize: 40; showLabel: false; app: row.modelData; enabled: false }
            }
        }
    }
}

import QtQuick
import QtQuick.Shapes
import "Icons.js" as Icons

Item {
    id: root
    property string name
    property color color: Theme.text
    property real size: 24
    implicitWidth: size
    implicitHeight: size

    Loader {
        anchors.centerIn: parent
        sourceComponent: Backend.symbolFont !== "" ? glyph : shape
    }
    Component {
        id: glyph
        Text {
            text: root.name
            color: root.color
            font.family: Backend.symbolFont
            font.pixelSize: root.size
            font.variableAxes: ({ FILL: 1 })
        }
    }
    Component {
        id: shape
        Item {
            width: root.size; height: root.size
            Shape {
                width: 24; height: 24
                scale: root.size / 24
                transformOrigin: Item.TopLeft
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: -1
                    fillColor: root.color
                    fillRule: ShapePath.WindingFill
                    PathSvg { path: Icons.path(root.name) }
                }
            }
        }
    }
}

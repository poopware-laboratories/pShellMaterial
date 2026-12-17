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
        sourceComponent: Backend.symbolFont !== "" ? glyph : GraphicsInfo.api === GraphicsInfo.Software ? picture : shape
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
    // Without a GPU, Qt draws a Shape again for every frame and ignores the edges of a scrolling list.
    Component {
        id: picture
        Image {
            width: root.size; height: root.size
            sourceSize: Qt.size(width, height)
            source: {
                const c = root.color, rgb = [c.r, c.g, c.b].map(v => Math.round(v * 255)).join(",")
                const d = Icons.path(root.name)
                return d ? "data:image/svg+xml;utf8," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="rgb(${rgb})" fill-opacity="${c.a}" d="${d}"/></svg>`) : ""
            }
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

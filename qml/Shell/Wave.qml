import QtQuick
import QtQuick.Shapes
// Everything below a soft wavy line.
Shape {
    id: root
    property real level: 0.5
    property real swell: 0.03
    property real turns: 1
    property real phase: 0
    property color color
    preferredRendererType: Shape.CurveRenderer
    ShapePath {
        strokeWidth: -1
        fillColor: root.color
        PathPolyline {
            path: {
                const p = [Qt.point(0, root.height)]
                for (let i = 0; i <= 60; i++) p.push(Qt.point(root.width * i / 60, root.height * (root.level + root.swell * Math.sin(root.phase + i / 60 * root.turns * 2 * Math.PI))))
                p.push(Qt.point(root.width, root.height))
                return p
            }
        }
    }
}

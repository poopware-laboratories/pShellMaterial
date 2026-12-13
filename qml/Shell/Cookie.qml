import QtQuick
import QtQuick.Shapes
// Material 3 Expressive "cookie": a circle with n soft lobes.
Shape {
    id: root
    property int lobes: 9
    property real depth: 0.06
    property color color
    preferredRendererType: Shape.CurveRenderer
    ShapePath {
        strokeWidth: -1
        fillColor: root.color
        PathPolyline {
            path: {
                const r = Math.min(root.width, root.height) / 2, p = []
                for (let i = 0; i <= 180; i++) {
                    const a = i / 180 * 2 * Math.PI, d = r * (1 - root.depth + root.depth * Math.cos(root.lobes * a))
                    p.push(Qt.point(root.width / 2 + d * Math.sin(a), root.height / 2 - d * Math.cos(a)))
                }
                return p
            }
        }
    }
}

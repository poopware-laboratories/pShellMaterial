.pragma library
// Screen cutouts: ready-made profiles, and where the status bar can draw around one.
// Sizes are in layout units on a screen about 412 wide. They are close estimates;
// Settings lets people nudge them until the outline matches their phone.
var presets = [
    { name: "None", cut: { cutout: "none", cutX: 0.5, cutY: 8, cutW: 24, cutH: 24 } },
    { name: "Punch hole, centre", cut: { cutout: "hole", cutX: 0.5, cutY: 9, cutW: 24, cutH: 24 } },
    { name: "Punch hole, left", cut: { cutout: "hole", cutX: 0.09, cutY: 9, cutW: 26, cutH: 26 } },
    { name: "Galaxy S10 / S10e", cut: { cutout: "hole", cutX: 0.915, cutY: 9, cutW: 28, cutH: 28 } },
    { name: "Galaxy S10+", cut: { cutout: "hole", cutX: 0.865, cutY: 9, cutW: 62, cutH: 28 } },
    { name: "Teardrop", cut: { cutout: "drop", cutX: 0.5, cutY: 0, cutW: 34, cutH: 28 } },
    { name: "iPhone notch", cut: { cutout: "notch", cutX: 0.5, cutY: 0, cutW: 222, cutH: 32 } },
    { name: "iPhone notch, small", cut: { cutout: "notch", cutX: 0.5, cutY: 0, cutW: 170, cutH: 34 } },
    { name: "iPhone island", cut: { cutout: "hole", cutX: 0.5, cutY: 11, cutW: 126, cutH: 37 } }
]
function matches(p, cfg) {
    return Object.keys(p.cut).every(k => typeof p.cut[k] === "string" ? p.cut[k] === cfg[k] : Math.abs(p.cut[k] - cfg[k]) < 0.001)
        || (p.cut.cutout === "none" && cfg.cutout === "none")
}
// -> { height, y, left: {x, w}, right: {x, w}, compact, below }; y is the content's centre line.
function layout(w, c, pad) {
    function split(a, b) { const m = a + (b - a) * 0.5; return [{ x: a, w: m - a }, { x: m, w: b - m }] }
    function make(l, r, height, y, below) { return { left: l, right: r, height: height, y: y, compact: r.w < 110, below: below } }
    const all = split(pad, w - pad)
    if (c.cutout === "none") return make(all[0], all[1], 36, 18, false)
    const gap = 8, a = w * c.cutX - c.cutW / 2 - gap, b = w * c.cutX + c.cutW / 2 + gap
    const bottom = c.cutY + c.cutH, height = Math.max(36, Math.round(bottom + 6))
    const y = Math.max(16, c.cutout === "hole" ? c.cutY + c.cutH / 2 : Math.min(bottom / 2 + 2, height - 14))
    const roomL = a - pad, roomR = w - pad - b
    if (roomL >= 56 && roomR >= 56) return make({ x: pad, w: roomL }, { x: b, w: roomR }, height, y, false)
    if (roomL >= roomR && roomL >= 160) { const s = split(pad, a); return make(s[0], s[1], height, y, false) }
    if (roomR >= 160) { const s = split(b, w - pad); return make(s[0], s[1], height, y, false) }
    return make(all[0], all[1], height + 24, height + 8, true)      // too wide to sit beside
}

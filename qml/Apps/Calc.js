.pragma library
// Recursive-descent calculator. Returns a number, or NaN when malformed.
function evaluate(src) {
    const t = src.replace(/\s/g, "").match(/\d+\.?\d*|\.\d+|[-+×÷%()]|./g) || []
    let i = 0
    function atom() {
        const k = t[i++]
        if (k === "(") { const v = sum(); return t[i++] === ")" ? v : NaN }
        if (k === "−" || k === "-") return -factor()
        return /^[\d.]/.test(k || "") ? parseFloat(k) : NaN
    }
    function factor() { let v = atom(); while (t[i] === "%") { i++; v /= 100 } return v }
    function product() {
        let v = factor()
        for (;;) {
            if (t[i] === "×") { i++; v *= factor() }
            else if (t[i] === "÷") { i++; const d = factor(); v = d === 0 ? NaN : v / d }
            else if (t[i] === "(") v *= factor()
            else return v
        }
    }
    function sum() {
        let v = product()
        for (;;) {
            if (t[i] === "+") { i++; v += product() }
            else if (t[i] === "−" || t[i] === "-") { i++; v -= product() }
            else return v
        }
    }
    const v = sum()
    return i === t.length ? v : NaN
}
function format(v) {
    if (!isFinite(v)) return "Can't calculate"
    return String(parseFloat(v.toPrecision(12))).replace("-", "−")
}

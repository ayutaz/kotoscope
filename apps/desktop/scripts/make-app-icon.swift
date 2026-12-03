// Draws the KotoScope settings-app icon source: a 1024x1024 PNG with the glyph 言 in white
// on a rounded, colored square. Only the system font is used (no third-party artwork).
// Usage: swift apps/desktop/scripts/make-app-icon.swift <output.png>
// Then:  npx --yes @tauri-apps/cli@2.13.0 icon <output.png> -o apps/desktop/src-tauri/icons
import AppKit

let side = 1024
guard CommandLine.arguments.count == 2 else {
    FileHandle.standardError.write("usage: make-app-icon.swift <output.png>\n".data(using: .utf8)!)
    exit(2)
}
let out = URL(fileURLWithPath: CommandLine.arguments[1])

guard let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
    samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
    bytesPerRow: 0, bitsPerPixel: 0
) else {
    FileHandle.standardError.write("cannot allocate bitmap\n".data(using: .utf8)!)
    exit(1)
}
rep.size = NSSize(width: side, height: side)

NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)

let full = NSRect(x: 0, y: 0, width: side, height: side)
NSColor.clear.set()
full.fill()

// Rounded square with a small margin (macOS-style icon grid: ~10% inset).
let tile = full.insetBy(dx: 100, dy: 100)
let path = NSBezierPath(roundedRect: tile, xRadius: 180, yRadius: 180)
let gradient = NSGradient(
    starting: NSColor(calibratedRed: 0.13, green: 0.36, blue: 0.62, alpha: 1),
    ending: NSColor(calibratedRed: 0.09, green: 0.22, blue: 0.42, alpha: 1)
)
gradient?.draw(in: path, angle: -90)

// Glyph.
let glyph = "言" as NSString
let font = NSFont.systemFont(ofSize: 560, weight: .semibold)
let attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.white]
let size = glyph.size(withAttributes: attributes)
let origin = NSPoint(x: tile.midX - size.width / 2, y: tile.midY - size.height / 2)
glyph.draw(at: origin, withAttributes: attributes)

NSGraphicsContext.restoreGraphicsState()

guard let png = rep.representation(using: .png, properties: [:]) else {
    FileHandle.standardError.write("cannot encode PNG\n".data(using: .utf8)!)
    exit(1)
}
do {
    try png.write(to: out)
} catch {
    FileHandle.standardError.write("cannot write \(out.path): \(error)\n".data(using: .utf8)!)
    exit(1)
}

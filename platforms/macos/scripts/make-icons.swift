// Generates the input-menu icons (template PDFs: black glyph on transparent background).
// Usage: swift scripts/make-icons.swift <output-directory>
// Output: KotoScope.pdf (input method), japanese.pdf (あ), roman.pdf (A).
import AppKit

func makeIcon(glyph: String, boxed: Bool, to url: URL) throws {
    var box = CGRect(x: 0, y: 0, width: 18, height: 16)
    guard let ctx = CGContext(url as CFURL, mediaBox: &box, nil) else {
        throw NSError(domain: "make-icons", code: 1, userInfo: [NSLocalizedDescriptionKey: "cannot create \(url.path)"])
    }
    ctx.beginPDFPage(nil)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: false)
    NSColor.black.set()
    if boxed {
        let frame = NSBezierPath(roundedRect: box.insetBy(dx: 1, dy: 1), xRadius: 3, yRadius: 3)
        frame.lineWidth = 1.2
        frame.stroke()
    }
    let font = NSFont.systemFont(ofSize: 11, weight: .semibold)
    let attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.black]
    let size = (glyph as NSString).size(withAttributes: attributes)
    let origin = NSPoint(x: (box.width - size.width) / 2, y: (box.height - size.height) / 2)
    (glyph as NSString).draw(at: origin, withAttributes: attributes)
    NSGraphicsContext.restoreGraphicsState()
    ctx.endPDFPage()
    ctx.closePDF()
}

let args = CommandLine.arguments
guard args.count == 2 else {
    FileHandle.standardError.write("usage: make-icons.swift <output-directory>\n".data(using: .utf8)!)
    exit(2)
}
let out = URL(fileURLWithPath: args[1], isDirectory: true)
do {
    try FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)
    try makeIcon(glyph: "言", boxed: true, to: out.appendingPathComponent("KotoScope.pdf"))
    try makeIcon(glyph: "あ", boxed: true, to: out.appendingPathComponent("japanese.pdf"))
    try makeIcon(glyph: "A", boxed: true, to: out.appendingPathComponent("roman.pdf"))
} catch {
    FileHandle.standardError.write("make-icons: \(error)\n".data(using: .utf8)!)
    exit(1)
}

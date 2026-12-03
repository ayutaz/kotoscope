import AppKit
import KotoScopeIMECore

/// Candidate window: a borderless, non-activating NSPanel (as recommended in
/// docs/research/native-ime-platforms.md §2.1 — macSKK / Squirrel / azooKey do the same instead of
/// IMKCandidates). Borderless is required: a titled panel steals focus and triggers deactivateServer.
final class CandidatePanel {
    var onSelect: ((Int) -> Void)?

    private let panel: NSPanel
    private let listView = CandidateListNSView()

    init() {
        panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
                        styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: true)
        panel.level = .popUpMenu
        panel.hasShadow = true
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hidesOnDeactivate = false
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        panel.contentView = listView
        listView.onClick = { [weak self] index in self?.onSelect?(index) }
    }

    /// - Parameter caretRect: rectangle of the marked text in screen coordinates (may be `.zero`).
    func show(_ list: CandidateListView, caretRect: NSRect) {
        listView.list = list
        let size = listView.fittingSize
        let screen = NSScreen.screens.first { $0.frame.contains(caretRect.origin) } ?? NSScreen.main
        let visible = screen?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        var origin = NSPoint(x: caretRect.minX, y: caretRect.minY - size.height - 4)
        if origin.y < visible.minY { origin.y = caretRect.maxY + 4 }  // no room below → above
        origin.x = min(max(visible.minX, origin.x), visible.maxX - size.width)
        panel.setFrame(NSRect(origin: origin, size: size), display: true)
        panel.orderFrontRegardless()
    }

    func hide() {
        panel.orderOut(nil)
    }
}

/// Draws one page of candidates: "1  漢字   PJ:infra".
final class CandidateListNSView: NSView {
    var list: CandidateListView? { didSet { invalidateIntrinsicContentSize(); needsDisplay = true } }
    var onClick: ((Int) -> Void)?

    private let font = NSFont.systemFont(ofSize: 15)
    private let annotationFont = NSFont.systemFont(ofSize: 11)
    private let padding: CGFloat = 6
    private var rowHeight: CGFloat { ceil(font.ascender - font.descender + font.leading) + 6 }

    override var isFlipped: Bool { true }

    override var fittingSize: NSSize {
        guard let list else { return .zero }
        let rows = Array(list.pageItems)
        var width: CGFloat = 120
        for (i, row) in rows.enumerated() {
            width = max(width, rowWidth(index: i, row: row))
        }
        let footer: CGFloat = list.items.count > list.pageSize ? rowHeight : 0
        return NSSize(width: ceil(width + padding * 2), height: CGFloat(rows.count) * rowHeight + footer + padding * 2)
    }

    private func label(_ i: Int) -> String { "\(i + 1)" }

    private func rowWidth(index: Int, row: CandidateRow) -> CGFloat {
        var w = (label(index) as NSString).size(withAttributes: [.font: font]).width + 12
        w += (row.text as NSString).size(withAttributes: [.font: font]).width
        if let a = row.annotation {
            w += 16 + (a as NSString).size(withAttributes: [.font: annotationFont]).width
        }
        return w
    }

    override func draw(_ dirtyRect: NSRect) {
        let background = NSBezierPath(roundedRect: bounds, xRadius: 6, yRadius: 6)
        NSColor.windowBackgroundColor.setFill()
        background.fill()
        NSColor.separatorColor.setStroke()
        background.stroke()
        guard let list else { return }
        let selectedInPage = list.selectedIndex - list.pageStart
        for (i, row) in list.pageItems.enumerated() {
            let rect = NSRect(x: padding, y: padding + CGFloat(i) * rowHeight, width: bounds.width - padding * 2,
                              height: rowHeight)
            let selected = i == selectedInPage
            if selected {
                NSColor.selectedContentBackgroundColor.setFill()
                NSBezierPath(roundedRect: rect, xRadius: 4, yRadius: 4).fill()
            }
            let textColor: NSColor = selected ? .alternateSelectedControlTextColor : .labelColor
            let subColor: NSColor = selected ? .alternateSelectedControlTextColor : .secondaryLabelColor
            var x = rect.minX + 4
            let y = rect.minY + 3
            (label(i) as NSString).draw(at: NSPoint(x: x, y: y), withAttributes: [.font: font, .foregroundColor: subColor])
            x += (label(i) as NSString).size(withAttributes: [.font: font]).width + 8
            (row.text as NSString).draw(at: NSPoint(x: x, y: y), withAttributes: [.font: font, .foregroundColor: textColor])
            if let a = row.annotation {
                let size = (a as NSString).size(withAttributes: [.font: annotationFont])
                (a as NSString).draw(at: NSPoint(x: rect.maxX - size.width - 4, y: y + 3),
                                     withAttributes: [.font: annotationFont, .foregroundColor: subColor])
            }
        }
        if list.items.count > list.pageSize {
            let page = "\(list.selectedIndex + 1) / \(list.items.count)"
            let size = (page as NSString).size(withAttributes: [.font: annotationFont])
            (page as NSString).draw(
                at: NSPoint(x: bounds.maxX - padding - size.width - 4, y: bounds.maxY - padding - rowHeight + 4),
                withAttributes: [.font: annotationFont, .foregroundColor: NSColor.secondaryLabelColor])
        }
    }

    override func mouseDown(with event: NSEvent) {
        guard let list else { return }
        let p = convert(event.locationInWindow, from: nil)
        let row = Int((p.y - padding) / rowHeight)
        guard row >= 0, row < list.pageItems.count else { return }
        onClick?(list.pageStart + row)
    }
}

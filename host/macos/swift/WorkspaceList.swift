import AppKit

/// A vibrant header may be composited over a dark sidebar or a plain scroll background.
/// Resolve both surfaces using the view's current appearance on each AppKit draw.
private final class MacTableHeading: NSTableHeaderCell {
  override func draw(withFrame frame: NSRect, in controlView: NSView) {
    controlView.effectiveAppearance.performAsCurrentDrawingAppearance {
      NSColor.windowBackgroundColor.setFill()
      frame.fill()
      NSColor.separatorColor.setFill()
      NSRect(x: frame.maxX - 1, y: frame.minY, width: 1, height: frame.height).fill()
      NSRect(x: frame.minX, y: frame.maxY - 1, width: frame.width, height: 1).fill()
      let label = NSAttributedString(
        string: stringValue,
        attributes: [
          .foregroundColor: NSColor.labelColor,
          .font: NSFont.systemFont(ofSize: NSFont.smallSystemFontSize, weight: .medium),
        ])
      label.draw(at: NSPoint(x: frame.minX + 9, y: frame.midY - label.size().height / 2))
    }
  }
}

private var macTableIDs: [String] { ["Title", "Details"] }

extension MacDataTable {
  func page(_ root: UInt32, _ snapshot: Snapshot, _ changed: Set<UInt32>?) -> UInt32? { root }
}

private struct MacTableCells: Equatable {
  let title, detail: String
  var owner: UInt32? { nil }

  init(_ id: UInt32, _ snapshot: Snapshot) {
    let parts = snapshot.subtree([id]).map(snapshot.text).filter { !$0.isEmpty }
    let name = snapshot.name(id)
    let first = name.isEmpty ? parts.first ?? "" : name
    title = first
    detail = parts.filter { $0 != first }.joined(separator: "  ")
  }

  subscript(key: String) -> String? { key == "Title" ? title : detail }
}

func macTableScroll(_ root: UInt32, _ snapshot: Snapshot) -> UInt32? { root }

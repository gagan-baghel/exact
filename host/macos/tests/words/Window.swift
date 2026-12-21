private struct Page: Equatable {
  var headings, ids: [String]
  var rows: [[String]]
  var selected: Int
  var word, detail: String?
  var actions: String
  var directions: [NSAccessibilitySortDirection]
  var arrows: [Data]
}

extension ExactMacAppDelegate {
  @MainActor func exerciseWindow() {
    guard let window, let host = sessionView, let workspace = host.workspaceStorage as? MacWorkspace
    else { fatalError("Missing workspace") }
    func settle() {
      let deadline = Date().addingTimeInterval(15)
      while (!macDraftReady(host) || host.testIds.isEmpty) && Date() < deadline {
        _ = RunLoop.main.run(mode: .default, before: Date().addingTimeInterval(0.05))
      }
      precondition(macDraftReady(host))
      window.layoutIfNeeded()
    }
    settle()
    if !workspace.showingTable { workspace.toggleTable() }
    settle()
    let table = window.firstResponder as! NSTableView
    let header = table.headerView!
    let columns = table.tableColumns
    let headings = ["Word", "Meaning", "Times Read", "Last Read"]
    let ids = ["word-heading", "meaning-heading", "reads", "last"]
    let rook = ["rook", "a bird", "2", "Today"]
    let fern = ["fern", "a plant", "10", "Yesterday"]
    var report: [String] = []
    func click(_ index: Int) {
      let rect = header.headerRect(ofColumn: index)
      let point = header.convert(NSPoint(x: rect.midX, y: rect.midY), to: nil)
      func mouse(_ type: NSEvent.EventType) -> NSEvent {
        NSEvent.mouseEvent(
          with: type, location: point, modifierFlags: [],
          timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
          context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!
      }
      NSApp.postEvent(mouse(.leftMouseUp), atStart: true)
      header.mouseDown(with: mouse(.leftMouseDown))
      settle()
    }
    // Compare the rendered header with AppKit drawing the requested arrow independently.
    func draw(_ cell: NSTableHeaderCell, adding direction: NSAccessibilitySortDirection = .unknown)
      -> Data
    {
      let frame = NSRect(x: 0, y: 0, width: 150, height: 26)
      let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: 150, pixelsHigh: 26, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 600, bitsPerPixel: 32)!
      NSGraphicsContext.saveGraphicsState()
      defer { NSGraphicsContext.restoreGraphicsState() }
      NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
      NSColor.white.setFill()
      frame.fill()
      cell.draw(withFrame: frame, in: header)
      if direction != .unknown {
        cell.drawSortIndicator(
          withFrame: frame, in: header, ascending: direction == .ascending, priority: 0)
      }
      return Data(bytes: bitmap.bitmapData!, count: bitmap.bytesPerRow * bitmap.pixelsHigh)
    }
    func reference(_ column: NSTableColumn, _ direction: NSAccessibilitySortDirection) -> Data {
      let cell = column.headerCell
      let original = cell.accessibilitySortDirection()
      defer { cell.setAccessibilitySortDirection(original) }
      cell.setAccessibilitySortDirection(.unknown)
      return draw(cell, adding: direction)
    }
    func check(_ index: Int, _ sorts: Int, _ sorted: Int? = nil, _ ascending: Bool = true) {
      let directions: [NSAccessibilitySortDirection] = headings.indices.map {
        $0 == sorted ? (ascending ? .ascending : .descending) : .unknown
      }
      let actual = Page(
        headings: columns.map { $0.headerCell.stringValue },
        ids: columns.map { $0.identifier.rawValue },
        rows: (0..<table.numberOfRows).map { row in
          columns.map {
            table.dataSource!.tableView!(table, objectValueFor: $0, row: row) as! String
          }
        },
        selected: table.selectedRow, word: workspace.text("word"),
        detail: workspace.text("meaning"),
        actions: host.snapshot!.text(host.testIds.first { $0.value == "counts" }!.key),
        directions: columns.map { $0.headerCell.accessibilitySortDirection() },
        arrows: columns.map { draw($0.headerCell) })
      let expected = Page(
        headings: headings, ids: ids, rows: index == 0 ? [rook, fern] : [fern, rook],
        selected: index, word: "rook", detail: "a bird", actions: "\(sorts)/1",
        directions: directions,
        arrows: zip(columns, directions).map(reference))
      report.append(
        "\(actual.actions) \(actual.rows) selected \(actual.selected) AX \(actual.directions.map { $0.rawValue })"
      )
      try! JSONEncoder().encode(report).write(to: URL(fileURLWithPath: "report.json"))
      precondition(actual == expected, "Unexpected table \(actual), expected \(expected)")
      _ = try! host.captureSnapshotPNG(to: URL(fileURLWithPath: "sort-\(sorts).png"))
      if sorts == 1 {
        func refuses(_ seed: (inout Page) -> Void) {
          var page = actual
          seed(&page)
          precondition(page != expected)
        }
        refuses { $0.headings[0] = "Title" }
        refuses { $0.ids[2] = "Times Read" }
        refuses { $0.rows.insert(headings, at: 0) }
        refuses { $0.rows[0][1] = fern[1] }
        refuses { $0.rows.reverse() }
        refuses { $0.selected = 1 }
        refuses { $0.word = fern[0] }
        refuses { $0.detail = fern[1] }
        refuses { $0.actions = "0/1" }
        refuses { $0.actions = "2/1" }
        refuses { $0.actions = "1/2" }
        refuses { $0.directions[2] = .descending }
        refuses { $0.arrows[2] = reference(columns[2], .unknown) }
      }
    }
    table.selectRowIndexes(IndexSet(integer: 1), byExtendingSelection: false)
    settle()
    check(1, 0)
    click(2)
    check(0, 1, 2)
    click(1)
    check(0, 1, 2)
    click(2)
    check(1, 2, 2, false)
    click(3)
    check(1, 3, 3)
    click(3)
    check(0, 4, 3, false)
  }
}

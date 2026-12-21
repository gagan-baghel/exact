import AppKit

private final class MacTableHeading: NSTableHeaderCell {
  var actionNode: ExactSceneNode?
  var nodes = Set<UInt32>()

  override func draw(withFrame frame: NSRect, in controlView: NSView) {
    super.draw(withFrame: frame, in: controlView)
    let direction = accessibilitySortDirection()
    if direction != .unknown {
      drawSortIndicator(
        withFrame: frame, in: controlView, ascending: direction == .ascending, priority: 0)
    }
  }
}

extension MacDataTable {
  func tableView(_ tableView: NSTableView, didClick column: NSTableColumn) {
    if let action = (column.headerCell as? MacTableHeading)?.actionNode {
      _ = host?.performAccessiblePress(action.node, queuedGeneration: action.generation)
    }
  }

  func page(_ root: UInt32, _ snapshot: Snapshot, _ changed: Set<UInt32>?) -> UInt32? {
    let groups = snapshot.children(root)
    guard groups.count == 2, let row = snapshot.firstChild(groups[0]) else { return nil }
    for (key, id) in zip(macTableIDs, snapshot.children(row)) {
      guard let column = table.tableColumn(withIdentifier: .init(key)),
        let cell = column.headerCell as? MacTableHeading
      else { continue }
      if let changed, cell.nodes.contains(id), cell.nodes.isDisjoint(with: changed) { continue }
      let contents = snapshot.subtree([id])
      cell.nodes = Set(contents)
      cell.actionNode = snapshot.children(id).compactMap { snapshot.node($0) }.first {
        $0.flags & SceneFlag.pressable != 0
      }
      let state: ExactSceneAuthored? = snapshot.row(id, .authored)
      let bits = state?.state ?? 0
      let direction: NSAccessibilitySortDirection =
        bits & macAscending != 0 ? .ascending : bits & macDescending != 0 ? .descending : .unknown
      let label = contents.map(snapshot.text).filter { !$0.isEmpty }.joined(separator: " ")
      if cell.stringValue != label || cell.accessibilitySortDirection() != direction {
        cell.stringValue = label
        cell.setAccessibilitySortDirection(direction)
        table.headerView?.needsDisplay = true
      }
    }
    return groups[1]
  }
}

private struct MacTableCells: Equatable {
  let owner: UInt32?
  let cells: [String]

  init(_ id: UInt32, _ snapshot: Snapshot) {
    owner = UInt32(exactly: snapshot.parent(snapshot.parent(id)))
    cells =
      owner.map(snapshot.children)?.map {
        snapshot.subtree([$0]).map(snapshot.text).filter { !$0.isEmpty }.joined(separator: " ")
      } ?? []
  }

  subscript(key: String) -> String? {
    guard let i = macTableIDs.firstIndex(of: key), cells.indices.contains(i) else { return nil }
    return cells[i]
  }
}

func macTableScroll(_ root: UInt32, _ snapshot: Snapshot) -> UInt32? {
  UInt32(exactly: snapshot.parent(root))
}

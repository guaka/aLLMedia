import Foundation

struct Item: Identifiable {
    let url: URL
    let kind: String
    var id: URL { url }
    var title: String { url.deletingPathExtension().lastPathComponent }
}

enum Library {
    static let directory: URL = {
        #if DEBUG && targetEnvironment(simulator)
        if ProcessInfo.processInfo.environment["TEST_EPUB"] != nil {
            return URL.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        }
        #endif
        return URL.applicationSupportDirectory.appending(path: "Library", directoryHint: .isDirectory)
    }()

    static func load(_ sources: [URL]) throws -> ([Item], Int) {
        let fm = FileManager.default
        var folder = directory
        try fm.createDirectory(at: folder, withIntermediateDirectories: true)
        #if DEBUG && targetEnvironment(simulator)
        if let encoded = ProcessInfo.processInfo.environment["TEST_EPUB"], let book = Data(base64Encoded: encoded) {
            try book.write(to: folder.appendingPathComponent("Novel.epub"))
            try Data().write(to: folder.appendingPathComponent("Finale.S01E09.MP4"))
        }
        #endif
        var attributes = URLResourceValues()
        attributes.isExcludedFromBackup = true
        try folder.setResourceValues(attributes)
        var skipped = 0
        for source in sources {
            let scoped = source.startAccessingSecurityScopedResource()
            defer { if scoped { source.stopAccessingSecurityScopedResource() } }
            do {
                let name = source.lastPathComponent
                let values = try source.resourceValues(forKeys: [.isRegularFileKey, .isSymbolicLinkKey])
                guard values.isRegularFile == true, values.isSymbolicLink != true,
                      !request("kind", name).isEmpty else {
                    skipped += 1
                    continue
                }
                let temp = folder.appendingPathComponent(".\(UUID())")
                defer { try? fm.removeItem(at: temp) }
                try fm.copyItem(at: source, to: temp)
                try fm.moveItem(at: temp, to: folder.appendingPathComponent(name))
            } catch { skipped += 1 }
        }
        let urls = try fm.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil, options: .skipsHiddenFiles)
        let items = urls.map { Item(url: $0, kind: request("kind", $0.lastPathComponent)) }
            .filter { !$0.kind.isEmpty }
            .sorted { $0.title.localizedStandardCompare($1.title) == .orderedAscending }
        return (items, skipped)
    }
}

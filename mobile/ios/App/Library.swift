import SwiftUI
import UniformTypeIdentifiers

@main
struct AllMedia: App {
    var body: some Scene {
        WindowGroup { LibraryView() }
    }
}

private struct LibraryView: View {
    @State private var items: [Item] = []
    @State private var category = ""
    @State private var query = ""
    @State private var picking = false
    @State private var helping = false
    @State private var busy = false
    @State private var errorText: String?

    private var results: [Item] {
        items.filter { (category.isEmpty || $0.kind == category) && request("match", $0.title, query) == "yes" }
    }

    @MainActor private func refresh(_ urls: [URL]) async {
        busy = true
        defer { busy = false }
        do {
            let (loaded, skipped) = try await Task.detached { try Library.load(urls) }.value
            items = loaded
            if skipped > 0 { errorText = "\(skipped) skipped: duplicate, unsupported or unavailable files." }
        } catch { errorText = "Could not load your library." }
    }

    var body: some View {
        NavigationStack {
            VStack {
                Picker("Category", selection: $category) {
                    ForEach(categories, id: \.self) { row in Text(row[0]).tag(row[1]) }
                }.pickerStyle(.segmented).padding(.horizontal)
                if busy { ProgressView() }
                let visible = results
                if visible.isEmpty {
                    ContentUnavailableView(items.isEmpty ? "Your library is empty" : "No matches",
                        systemImage: "books.vertical",
                        description: Text(items.isEmpty ? "Import books, music or videos to keep a copy offline." : "Try a different search or category."))
                } else {
                    List(visible) { item in
                        NavigationLink {
                            Group {
                                switch item.url.pathExtension.lowercased() {
                                case "epub": Reader(url: item.url)
                                case "pdf": PDFReader(url: item.url)
                                default: Player(url: item.url)
                                }
                            }.navigationTitle(item.title).navigationBarTitleDisplayMode(.inline)
                        } label: {
                            VStack(alignment: .leading) {
                                Text(item.title)
                                Text(item.url.pathExtension.uppercased()).font(.caption).foregroundStyle(.secondary)
                            }
                        }.swipeActions {
                            Button("Remove copy", role: .destructive) {
                                do {
                                    try FileManager.default.removeItem(at: item.url)
                                    item.url.checkpoint(0)
                                    items.removeAll { $0.id == item.id }
                                } catch { errorText = "Could not remove copy." }
                            }
                        }
                    }
                }
            }
            .navigationTitle("Library")
            .searchable(text: $query)
            .toolbar {
                Button("Help") { helping = true }
                Button("Import", systemImage: "plus") { picking = true }.disabled(busy)
            }
            .sheet(isPresented: $helping) { Assistant() }
            .fileImporter(isPresented: $picking, allowedContentTypes: [.data],
                          allowsMultipleSelection: true) { result in
                switch result {
                case .success(let urls): Task { await refresh(urls) }
                case .failure: errorText = "Could not access the selected files."
                }
            }
            .alert("Library", isPresented: Binding(get: { errorText != nil }, set: { if !$0 { errorText = nil } })) {
                Button("OK") { errorText = nil }
            } message: { Text(errorText ?? "") }
        }.task { await refresh([]) }
    }
}

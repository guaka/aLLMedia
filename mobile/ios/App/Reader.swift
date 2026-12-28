import SwiftUI
import PDFKit

struct Reader: View {
    let url: URL
    @State private var paragraphs: [String]?
    @State private var position: Int?
    var body: some View {
        Group {
            if let paragraphs {
                if paragraphs.isEmpty {
                    Text("Cannot read this EPUB. Try a smaller, unencrypted book.")
                } else {
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 16) {
                            ForEach(paragraphs.indices, id: \.self) { Text(paragraphs[$0]).id($0) }
                        }.scrollTargetLayout().font(.system(.body, design: .serif)).padding()
                    }
                    .scrollPosition(id: $position, anchor: .top)
                    .onChange(of: position) { _, index in
                        if let index { url.checkpoint(index) }
                    }
                }
            } else { ProgressView() }
        }.task {
            let path = url.path
            let lines = await Task.detached {
                let data = Data(request("epub", path).utf8)
                return (try? JSONDecoder().decode([String].self, from: data)) ?? []
            }.value
            if !lines.isEmpty { position = min(url.resumeAt, lines.count - 1) }
            paragraphs = lines
        }
    }
}

struct PDFReader: UIViewRepresentable {
    let url: URL
    func makeUIView(context: Context) -> PDFView {
        let view = PDFView()
        view.autoScales = true
        view.document = PDFDocument(url: url)
        return view
    }
    func updateUIView(_ uiView: PDFView, context: Context) {}
}

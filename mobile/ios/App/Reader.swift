import SwiftUI
import PDFKit

struct Reader: View {
    let url: URL
    @State private var paragraphs: [String]?
    var body: some View {
        Group {
            if let paragraphs {
                if paragraphs.isEmpty {
                    Text("Cannot read this EPUB. Try a smaller, unencrypted book.")
                } else {
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 16) {
                            ForEach(paragraphs.indices, id: \.self) { Text(paragraphs[$0]) }
                        }.font(.system(.body, design: .serif)).padding()
                    }
                }
            } else { ProgressView() }
        }.task {
            let path = url.path
            paragraphs = await Task.detached {
                let data = Data(request("epub", path).utf8)
                return (try? JSONDecoder().decode([String].self, from: data)) ?? []
            }.value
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

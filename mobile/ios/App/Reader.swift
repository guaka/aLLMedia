import SwiftUI
import PDFKit

struct Reader: View {
    let url: URL
    @State private var paragraphs: [String]?
    @State private var position: Int?
    @State private var spoken: Int?
    var body: some View {
        VStack {
            if let paragraphs {
                if paragraphs.isEmpty {
                    Text("Cannot read this EPUB. Try a smaller, unencrypted book.")
                } else {
                    #if AM_KOKORO
                    SpeechControls(lines: paragraphs, position: $position, spoken: $spoken)
                        .onChange(of: spoken) { _, value in if let value { url.checkpoint(value) } }
                    #endif
                    ScrollView {
                        LazyVStack(alignment: .leading, spacing: 16) {
                            ForEach(paragraphs.indices, id: \.self) {
                                Text(paragraphs[$0]).background(spoken == $0 ? Color.accentColor.opacity(0.2) : Color.clear).id($0)
                            }
                        }.scrollTargetLayout().font(.system(.body, design: .serif)).padding()
                    }
                    .scrollPosition(id: $position, anchor: .top)
                    .onAppear {
                        // Apply the checkpoint after the scroll targets are mounted.
                        position = min(url.resumeAt, paragraphs.count - 1)
                    }
                    .onChange(of: position) { _, index in
                        if let index, spoken == nil { url.checkpoint(index) }
                    }
                }
            } else { ProgressView() }
        }.task {
            let path = url.path
            let lines = await Task.detached {
                let data = Data(request("epub", path).utf8)
                return (try? JSONDecoder().decode([String].self, from: data)) ?? []
            }.value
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

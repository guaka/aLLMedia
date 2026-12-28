import SwiftUI
import UniformTypeIdentifiers

private let support = URL.applicationSupportDirectory
private let voices = support.appendingPathComponent("Kokoro")
private let model = support.appendingPathComponent("assistant.gguf")

private func install(_ source: URL, ai: Bool) -> String {
    let access = source.startAccessingSecurityScopedResource()
    defer { if access { source.stopAccessingSecurityScopedResource() } }
    let fm = FileManager.default
    let temporary = support.appendingPathComponent(UUID().uuidString)
    defer { try? fm.removeItem(at: temporary) }
    do {
        let info = try source.resourceValues(forKeys: [.fileSizeKey, .isRegularFileKey, .isSymbolicLinkKey])
        guard info.isRegularFile == true, info.isSymbolicLink != true,
              let size = info.fileSize, size <= 400_000_000 else { return "Invalid file." }
        try fm.createDirectory(at: support, withIntermediateDirectories: true)
        try fm.copyItem(at: source, to: temporary)
        var target = ai ? model : voices
        let reply = request(ai ? "installModel" : "installVoice", temporary.path, target.path)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? target.setResourceValues(values)
        return reply
    } catch { return "Could not import this file." }
}

private func answer(_ question: String) -> String {
    var status = "off"
    #if AM_KOKORO
    status = FileManager.default.fileExists(atPath: voices.appendingPathComponent("pt/pt.onnx").path)
        ? "pt" : (FileManager.default.fileExists(atPath: voices.appendingPathComponent("tokens.txt").path) ? "multi" : "empty")
    #endif
    #if AM_ASSISTANT
    let prompt = request("prompt", status, question)
    if !question.isEmpty, !prompt.isEmpty, FileManager.default.fileExists(atPath: model.path),
       let output = am_answer(model.path, prompt) {
        defer { free(output) }
        if let text = String(validatingUTF8: output) { return text }
    }
    #endif
    return request("help", status, question)
}

struct Assistant: View {
    @State private var question = ""
    @State private var reply = answer("")
    @State private var busy = false
    @State private var picking = false
    @Environment(\.dismiss) private var dismiss

    private func run(_ action: @escaping @Sendable () -> String) {
        busy = true
        Task {
            reply = await Task.detached { action() }.value
            busy = false
        }
    }
    var body: some View {
        NavigationStack {
            Form {
                Text(reply)
                TextField("Ask about the app", text: $question)
                Button("Ask") { let q = question; run { answer(q) } }
                    .disabled(question.isEmpty || busy)
                if busy { ProgressView() }
                #if AM_ASSISTANT
                if FileManager.default.fileExists(atPath: model.path) {
                    Text("On-device Qwen · Answers may be inaccurate")
                    Button("Remove Qwen", role: .destructive) {
                        do { try FileManager.default.removeItem(at: model); reply = "Qwen removed" }
                        catch { reply = "Could not remove Qwen." }
                    }.disabled(busy)
                } else {
                    Button("Import Qwen3 0.6B GGUF") { picking = true }.disabled(busy)
                }
                #endif
            }.navigationTitle("Local assistant")
                .toolbar { Button("Close") { dismiss() } }
                .fileImporter(isPresented: $picking, allowedContentTypes: [.data]) { result in
                    if case .success(let url) = result { run { install(url, ai: true) } }
                }
        }
    }
}

#if AM_KOKORO
struct SpeechControls: View {
    let lines: [String]
    @Binding var position: Int?
    @Binding var spoken: Int?
    @State private var engine = AMNarrator()
    @State private var labels: [String] = []
    @State private var paused = false
    @State private var busy = false
    @State private var picking = false
    @State private var message = ""
    @AppStorage("voice") private var voice = 0
    @AppStorage("rate") private var rate = 1.0
    var body: some View {
        HStack {
            Menu(labels.isEmpty ? "Kokoro · Add voices" : "Voice") {
                Picker("Voice", selection: $voice) {
                    ForEach(labels.indices, id: \.self) { Text(labels[$0]).tag($0) }
                }
                Picker("Speed", selection: $rate) {
                    ForEach([0.75, 1.0, 1.25, 1.5], id: \.self) { Text("\($0, specifier: "%.2f")×").tag($0) }
                }
                Button("Import .amvoice") { picking = true }
                if !labels.isEmpty {
                    Button("Remove voice packs", role: .destructive) {
                        do { try FileManager.default.removeItem(at: voices); labels = []; message = "Voices removed" }
                        catch { message = "Could not remove packs." }
                    }
                }
            }.disabled(spoken != nil || busy)
            if busy { ProgressView() }
            if spoken != nil {
                Button(paused ? "Resume" : "Pause") {
                    if paused { engine.resume() } else { engine.pause() }
                    paused.toggle()
                }
                Button("Stop") { engine.stop() }
            } else if !labels.isEmpty {
                Button("Read aloud") {
                    paused = false
                    engine.start(lines, index: position ?? 0, voice: labels.indices.contains(voice) ? voice : 0, speed: Float(rate))
                }.disabled(busy)
            }
        }
        .onAppear {
            labels = engine.voices
            let current = $spoken, scroll = $position, feedback = $message
            engine.changed = { index, text in
                current.wrappedValue = index < 0 ? nil : index
                if index >= 0 { scroll.wrappedValue = index }
                feedback.wrappedValue = text
            }
        }
        .onDisappear { engine.changed = nil; engine.stop() }
        .fileImporter(isPresented: $picking, allowedContentTypes: [.data]) { result in
            if case .success(let source) = result {
                busy = true
                Task {
                    message = await Task.detached { install(source, ai: false) }.value
                    labels = engine.voices
                    busy = false
                }
            }
        }
        if !message.isEmpty { Text(message).font(.caption) }
    }
}
#endif

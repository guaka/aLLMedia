import SwiftUI
import AVKit

struct Player: View {
    let url: URL
    @State private var player = AVPlayer()
    @State private var failed = false
    @State private var observer: Any?

    private func save() {
        guard let item = player.currentItem, item.status == .readyToPlay else { return }
        let seconds = item.currentTime().seconds
        guard seconds.isFinite, seconds >= 0 else { return }
        url.checkpoint(seconds >= item.duration.seconds ? 0 : Int(seconds * 1000))
    }
    var body: some View {
        VideoPlayer(player: player)
            .overlay { if failed { Text("Cannot play this file on this device.").foregroundStyle(.white) } }
            .task {
                do {
                    let asset = AVURLAsset(url: url)
                    guard try await asset.load(.isPlayable) else { failed = true; return }
                    try Task.checkCancellation()
                    let session = AVAudioSession.sharedInstance()
                    try session.setCategory(.playback)
                    try session.setActive(true)
                    player.replaceCurrentItem(with: AVPlayerItem(asset: asset))
                    let start = url.resumeAt
                    if start > 0 {
                        await player.seek(to: CMTime(value: Int64(start), timescale: 1000))
                        try Task.checkCancellation()
                    }
                    observer = player.addPeriodicTimeObserver(forInterval: CMTime(seconds: 5, preferredTimescale: 1000), queue: .main) { _ in
                        save()
                    }
                    player.play()
                } catch { failed = true }
            }
            .onReceive(NotificationCenter.default.publisher(for: .AVPlayerItemDidPlayToEndTime)) { event in
                if let item = event.object as? AVPlayerItem, item === player.currentItem { url.checkpoint(0) }
            }
            .onDisappear {
                if let observer { player.removeTimeObserver(observer); self.observer = nil }
                save()
                player.pause()
                try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
            }
    }
}

import SwiftUI
import AVKit

struct Player: View {
    let url: URL
    @State private var player = AVPlayer()
    @State private var failed = false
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
                    player.play()
                } catch { failed = true }
            }
            .onDisappear {
                player.pause()
                try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
            }
    }
}

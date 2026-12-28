import AVFoundation
import Foundation

guard let input = readLine(), let url = URL(string: input) else { exit(1) }
let player = AVPlayer(url: url)
player.isMuted = true
let deadline = Date().addingTimeInterval(20)
while player.currentItem?.status == .unknown && Date() < deadline {
    RunLoop.main.run(until: Date().addingTimeInterval(0.05))
}
guard player.currentItem?.status == .readyToPlay else {
    print("AVPlayer could not prepare track; error code:", (player.currentItem?.error as NSError?)?.code ?? 0)
    exit(1)
}
print("AVPlayer ready; playback never started")

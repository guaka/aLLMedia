import Foundation

let categories: [[String]] = {
    let data = Data(request("categories", "").utf8)
    return (try? JSONDecoder().decode([[String]].self, from: data)) ?? []
}()

extension URL {
    var resumeAt: Int { Int(request("resume", path)) ?? 0 }

    func checkpoint(_ position: Int) {
        _ = request("save", path, String(position))
    }
}

func request(_ op: String, _ value: String, _ query: String = "") -> String {
    let result = am_request(op, value, query)
    defer { am_free(result) }
    return String(cString: result)
}

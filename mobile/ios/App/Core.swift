import Foundation

func request(_ op: String, _ value: String, _ query: String = "") -> String {
    let result = am_request(op, value, query)
    defer { am_free(result) }
    return String(cString: result)
}

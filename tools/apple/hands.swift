// Eyes and hands for the checks on a Mac: finds windows, reads the words in a picture, and clicks.

import AppKit
import Vision

struct Failure: Error, CustomStringConvertible {
    let description: String
}

/// The largest ordinary window of a program, as "number x y width height".
func window(of owner: String) throws -> String {
    let listed = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID)
    let windows = listed as? [[String: Any]] ?? []
    let owned = windows.filter {
        $0[kCGWindowOwnerName as String] as? String == owner
            && $0[kCGWindowLayer as String] as? Int == 0
    }
    let areas: [(Int, CGRect)] = owned.compactMap { window in
        guard let number = window[kCGWindowNumber as String] as? Int,
            let bounds = window[kCGWindowBounds as String] as? NSDictionary,
            let area = CGRect(dictionaryRepresentation: bounds)
        else { return nil }
        return (number, area)
    }
    guard let (number, area) = areas.max(by: { $0.1.width * $0.1.height < $1.1.width * $1.1.height })
    else { throw Failure(description: "\(owner) has no window") }
    return "\(number) \(Int(area.minX)) \(Int(area.minY)) \(Int(area.width)) \(Int(area.height))"
}

/// Every line of text in a picture, after its middle as a share of the picture's size.
func words(in path: String) throws -> [String] {
    guard let image = NSImage(contentsOfFile: path),
        let picture = image.cgImage(forProposedRect: nil, context: nil, hints: nil)
    else { throw Failure(description: "\(path) is not a picture") }
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    request.usesLanguageCorrection = false
    try VNImageRequestHandler(cgImage: picture).perform([request])
    return (request.results ?? []).compactMap { found in
        guard let text = found.topCandidates(1).first?.string else { return nil }
        let box = found.boundingBox
        return String(format: "%.4f %.4f ", box.midX, 1 - box.midY) + text
    }
}

func click(at point: CGPoint) {
    for kind in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
        let event = CGEvent(
            mouseEventSource: nil, mouseType: kind, mouseCursorPosition: point, mouseButton: .left)
        event?.post(tap: .cghidEventTap)
        usleep(80_000)
    }
}

/// How many colors a picture has, and the most common one. A window that draws nothing has one.
func colors(in path: String) throws -> String {
    guard let data = FileManager.default.contents(atPath: path),
        let picture = NSBitmapImageRep(data: data)
    else { throw Failure(description: "\(path) is not a picture") }
    var counts: [String: Int] = [:]
    for y in stride(from: 0, to: picture.pixelsHigh, by: 4) {
        for x in stride(from: 0, to: picture.pixelsWide, by: 4) {
            guard let color = picture.colorAt(x: x, y: y) else { continue }
            let parts = [color.redComponent, color.greenComponent, color.blueComponent]
            counts[parts.map { String(format: "%02X", Int($0 * 255)) }.joined(), default: 0] += 1
        }
    }
    let common = counts.max { $0.value < $1.value }?.key ?? "none"
    return "\(picture.pixelsWide) by \(picture.pixelsHigh), \(counts.count) colors, mostly \(common)"
}

let arguments = CommandLine.arguments.dropFirst()
do {
    switch (arguments.first, Array(arguments.dropFirst())) {
    case ("window", let rest) where rest.count == 1:
        print(try window(of: rest[0]))
    case ("words", let rest) where rest.count == 1:
        print(try words(in: rest[0]).joined(separator: "\n"))
    case ("colors", let rest) where rest.count == 1:
        print(try colors(in: rest[0]))
    case ("click", let rest) where rest.count == 2:
        guard let x = Double(rest[0]), let y = Double(rest[1]) else {
            throw Failure(description: "a click needs two numbers")
        }
        click(at: CGPoint(x: x, y: y))
    default:
        throw Failure(description: "usage: hands window|words|colors|click ...")
    }
} catch {
    FileHandle.standardError.write(Data("hands: \(error)\n".utf8))
    exit(1)
}

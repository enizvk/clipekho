// Draws the icons of the clip menu from src/icons.svg. Run from the project folder: swift scripts/menu-icons.swift
import AppKit

let names = ["clip", "text", "lock", "copy", "image", "globe", "open", "folder", "tag", "pencil", "save", "pin", "list", "block", "trash"]
let size = 36
let all = try! String(contentsOfFile: "src/icons.svg", encoding: .utf8)
try! FileManager.default.createDirectory(atPath: "src-tauri/icons/menu", withIntermediateDirectories: true)
for name in names {
    guard let start = all.range(of: "<symbol id=\"i-\(name)\" viewBox=\""), let end = all.range(of: "</symbol>", range: start.upperBound..<all.endIndex) else { fatalError("no icon \(name)") }
    let parts = all[start.upperBound..<end.lowerBound].split(separator: "\"", maxSplits: 1)
    let box = String(parts[0]), width = Double(box.split(separator: " ")[2])!
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"\(size)\" height=\"\(size)\" viewBox=\"\(box)\" fill=\"none\" stroke=\"#000\" stroke-width=\"\(1.3 * width / 16)\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\(parts[1].dropFirst())</svg>"
    let image = NSImage(data: Data(svg.utf8))!
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    image.draw(in: NSRect(x: 0, y: 0, width: size, height: size))
    try! bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "src-tauri/icons/menu/\(name).png"))
}

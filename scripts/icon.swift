// Draws the app and menu bar icons: swift scripts/icon.swift src-tauri/icons
// Then: yarn tauri icon src-tauri/icons/app.png -o src-tauri/icons (and delete the android and ios folders)
import AppKit

/// Paints into a grid of 100 x 100 with y going down
func png(_ name: String, _ px: Int, _ view: CGRect, _ paint: (CGContext) -> Void) {
    let c = CGContext(data: nil, width: px, height: px, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let k = CGFloat(px) / view.width
    c.translateBy(x: 0, y: CGFloat(px)); c.scaleBy(x: k, y: -k); c.translateBy(x: -view.minX, y: -view.minY)
    paint(c)
    let data = NSBitmapImageRep(cgImage: c.makeImage()!).representation(using: .png, properties: [:])!
    try! data.write(to: URL(fileURLWithPath: CommandLine.arguments[1]).appendingPathComponent(name))
}

/// A card whose notched side is the K and whose text lines are the E, with a clip on top
func mark(_ c: CGContext, _ color: CGColor) {
    func p(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: x, y: y + 5) }
    let card = CGMutablePath()
    card.move(to: p(50, 22))
    card.addArc(tangent1End: p(88.5, 22), tangent2End: p(62, 50), radius: 8)
    card.addLine(to: p(62, 50))
    card.addArc(tangent1End: p(88.5, 78), tangent2End: p(50, 78), radius: 8)
    card.addArc(tangent1End: p(22, 78), tangent2End: p(22, 50), radius: 9)
    card.addArc(tangent1End: p(22, 22), tangent2End: p(50, 22), radius: 9)
    card.closeSubpath()
    func box(_ r: CGRect, _ radius: CGFloat) { c.addPath(CGPath(roundedRect: r, cornerWidth: radius, cornerHeight: radius, transform: nil)); c.fillPath() }

    c.beginTransparencyLayer(auxiliaryInfo: nil)
    c.setFillColor(color); c.addPath(card); c.fillPath()
    c.setBlendMode(.clear)
    box(CGRect(x: 32, y: 12, width: 28, height: 24.5), 7)
    c.setLineWidth(5); c.setLineCap(.round)
    for (y, end) in [(47, 53.5), (57, 46.5), (67, 53.5)] as [(CGFloat, CGFloat)] { c.move(to: CGPoint(x: 35.5, y: y)); c.addLine(to: CGPoint(x: end, y: y)); c.strokePath() }
    c.setBlendMode(.normal); c.setFillColor(color)
    box(CGRect(x: 36, y: 16, width: 20, height: 16.5), 4.5)
    c.endTransparencyLayer()
}

func rgb(_ hex: Int) -> CGColor { CGColor(srgbRed: CGFloat(hex >> 16) / 255, green: CGFloat(hex >> 8 & 255) / 255, blue: CGFloat(hex & 255) / 255, alpha: 1) }

func tile(_ c: CGContext) {
    c.addPath(CGPath(roundedRect: CGRect(x: 0, y: 0, width: 100, height: 100), cornerWidth: 23, cornerHeight: 23, transform: nil)); c.clip()
    c.drawLinearGradient(CGGradient(colorsSpace: nil, colors: [rgb(0x19b8a6), rgb(0x0b6fd6)] as CFArray, locations: [0, 1])!, start: .zero, end: CGPoint(x: 100, y: 100), options: [])
    mark(c, rgb(0xffffff))
}
// The usual empty margin around macOS icons
png("app.png", 1024, CGRect(x: -12.1, y: -12.1, width: 124.2, height: 124.2), tile)
// Windows never recolors tray icons, so it gets the tile, with a little air around it
let whole = CGRect(x: -6, y: -6, width: 112, height: 112)
png("tray-windows.png", 32, whole, tile)
png("tray-windows-paused.png", 32, whole) { c in c.setAlpha(0.45); c.beginTransparencyLayer(auxiliaryInfo: nil); tile(c); c.endTransparencyLayer() }
// Only the shape counts here, the menu bar picks the color
let tray = CGRect(x: 10, y: 8, width: 83, height: 83)
png("tray.png", 44, tray) { mark($0, rgb(0)) }
png("tray-paused.png", 44, tray) { $0.setAlpha(0.45); mark($0, rgb(0)) }

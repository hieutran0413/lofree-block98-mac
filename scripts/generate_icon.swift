#!/usr/bin/env swift
import AppKit
import CoreGraphics
import Foundation

guard CommandLine.arguments.count >= 2 else {
    fputs("Usage: generate_icon.swift <output-dir>\n", stderr)
    exit(1)
}

let outDir = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
let iconsetDir = outDir.appendingPathComponent("AppIcon.iconset", isDirectory: true)
try FileManager.default.createDirectory(at: iconsetDir, withIntermediateDirectories: true)

func renderIcon(pixelSize: Int) -> NSBitmapImageRep {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: pixelSize,
        pixelsHigh: pixelSize,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    )!
    rep.size = NSSize(width: pixelSize, height: pixelSize)

    NSGraphicsContext.saveGraphicsState()
    let ctx = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.current = ctx
    let cg = ctx.cgContext

    let s = CGFloat(pixelSize)
    cg.clear(CGRect(x: 0, y: 0, width: s, height: s))

    let pad = s * (100.0 / 1024.0)
    let tileRect = CGRect(x: pad, y: pad, width: s - pad * 2.0, height: s - pad * 2.0)
    let cornerRadius = tileRect.width * 0.2237
    let tilePath = NSBezierPath(roundedRect: tileRect, xRadius: cornerRadius, yRadius: cornerRadius)

    // Tile drop shadow
    cg.saveGState()
    let shadow = NSShadow()
    shadow.shadowColor = NSColor(calibratedWhite: 0.0, alpha: 0.42)
    shadow.shadowOffset = NSSize(width: 0, height: -s * 0.018)
    shadow.shadowBlurRadius = s * 0.036
    shadow.set()
    NSColor.black.setFill()
    tilePath.fill()
    cg.restoreGState()

    cg.saveGState()
    tilePath.addClip()

    // Logi dark slate backdrop
    let bgGrad = NSGradient(
        colors: [
            NSColor(calibratedRed: 0.125, green: 0.145, blue: 0.180, alpha: 1.0),
            NSColor(calibratedRed: 0.075, green: 0.085, blue: 0.105, alpha: 1.0),
        ],
        atLocations: [0.0, 1.0],
        colorSpace: .deviceRGB
    )!
    bgGrad.draw(in: tileRect, angle: -90)

    // Subtle Logi cyan atmospheric glow
    let haloGrad = NSGradient(
        colors: [
            NSColor(calibratedRed: 0.00, green: 0.72, blue: 0.99, alpha: 0.28),
            NSColor(calibratedRed: 0.00, green: 0.72, blue: 0.99, alpha: 0.0),
        ]
    )!
    haloGrad.draw(
        fromCenter: NSPoint(x: s * 0.5, y: tileRect.maxY - tileRect.height * 0.2),
        radius: 0,
        toCenter: NSPoint(x: s * 0.5, y: tileRect.maxY - tileRect.height * 0.2),
        radius: tileRect.width * 0.72,
        options: []
    )

    // Retro Lofree Block 98 chassis
    let kbW = tileRect.width * 0.78
    let kbH = tileRect.height * 0.48
    let kbRect = CGRect(
        x: (s - kbW) * 0.5,
        y: (s - kbH) * 0.5,
        width: kbW,
        height: kbH
    )
    let kbPath = NSBezierPath(roundedRect: kbRect, xRadius: kbW * 0.075, yRadius: kbW * 0.075)

    cg.saveGState()
    let kbShadow = NSShadow()
    kbShadow.shadowColor = NSColor(calibratedWhite: 0.0, alpha: 0.55)
    kbShadow.shadowOffset = NSSize(width: 0, height: -s * 0.016)
    kbShadow.shadowBlurRadius = s * 0.032
    kbShadow.set()
    NSColor.black.setFill()
    kbPath.fill()
    cg.restoreGState()

    let chassisGrad = NSGradient(
        colors: [
            NSColor(calibratedRed: 0.92, green: 0.90, blue: 0.85, alpha: 1.0),
            NSColor(calibratedRed: 0.84, green: 0.81, blue: 0.76, alpha: 1.0),
        ]
    )!
    chassisGrad.draw(in: kbPath, angle: -90)

    // Top forehead LCD + orange rotary knob
    let deckY = kbRect.maxY - kbH * 0.26
    let lcdW = kbW * 0.28
    let lcdH = kbH * 0.14
    let lcdRect = CGRect(x: kbRect.midX - lcdW * 0.5, y: deckY, width: lcdW, height: lcdH)
    let lcdPath = NSBezierPath(roundedRect: lcdRect, xRadius: lcdH * 0.28, yRadius: lcdH * 0.28)
    NSColor(calibratedRed: 0.09, green: 0.10, blue: 0.12, alpha: 1.0).setFill()
    lcdPath.fill()

    // Cyan status dot inside LCD
    let ledSize = lcdH * 0.36
    let ledRect = CGRect(x: lcdRect.minX + lcdH * 0.3, y: lcdRect.midY - ledSize * 0.5, width: ledSize, height: ledSize)
    NSColor(calibratedRed: 0.00, green: 0.82, blue: 0.65, alpha: 1.0).setFill()
    NSBezierPath(ovalIn: ledRect).fill()

    // Orange Volume Knob top-right
    let knobD = kbH * 0.15
    let knobRect = CGRect(x: kbRect.maxX - kbW * 0.12, y: deckY - knobD * 0.04, width: knobD, height: knobD)
    NSColor(calibratedRed: 0.89, green: 0.37, blue: 0.23, alpha: 1.0).setFill()
    NSBezierPath(ovalIn: knobRect).fill()

    // Dark Mode Dial beside it
    let dialRect = CGRect(x: knobRect.minX - knobD * 1.25, y: knobRect.minY, width: knobD, height: knobD)
    NSColor(calibratedRed: 0.24, green: 0.25, blue: 0.28, alpha: 1.0).setFill()
    NSBezierPath(ovalIn: dialRect).fill()

    // Stylized key rows
    let rows = 4
    let cols = 10
    let gridPadX = kbW * 0.065
    let gridPadBottom = kbH * 0.08
    let gridW = kbW - gridPadX * 2.0
    let gridH = kbH * 0.58
    let cellW = gridW / CGFloat(cols)
    let cellH = gridH / CGFloat(rows)
    let gap = max(1.0, kbW * 0.009)

    for r in 0..<rows {
        for c in 0..<cols {
            let keyRect = CGRect(
                x: kbRect.minX + gridPadX + CGFloat(c) * cellW + gap * 0.5,
                y: kbRect.minY + gridPadBottom + CGFloat(rows - 1 - r) * cellH + gap * 0.5,
                width: cellW - gap,
                height: cellH - gap
            )
            let kp = NSBezierPath(roundedRect: keyRect, xRadius: cellW * 0.16, yRadius: cellW * 0.16)
            if (r == 0 && c == 0) || (r == 2 && c == 9) || (r == 3 && c == 9) {
                NSColor(calibratedRed: 0.89, green: 0.37, blue: 0.23, alpha: 1.0).setFill()
            } else if c == 0 || c >= 8 || r == 3 {
                NSColor(calibratedRed: 0.77, green: 0.75, blue: 0.70, alpha: 1.0).setFill()
            } else {
                NSColor(calibratedRed: 0.96, green: 0.94, blue: 0.90, alpha: 1.0).setFill()
            }
            kp.fill()
        }
    }

    cg.restoreGState()
    NSGraphicsContext.restoreGraphicsState()
    return rep
}

let specs: [(String, Int)] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
    ("icon_512x512@2x.png", 1024),
]

for (filename, px) in specs {
    let rep = renderIcon(pixelSize: px)
    let data = rep.representation(using: .png, properties: [:])!
    try data.write(to: iconsetDir.appendingPathComponent(filename))
}

let icnsPath = outDir.appendingPathComponent("AppIcon.icns").path
let proc = Process()
proc.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
proc.arguments = ["-c", "icns", iconsetDir.path, "-o", icnsPath]
try proc.run()
proc.waitUntilExit()
if proc.terminationStatus != 0 {
    fputs("iconutil failed\n", stderr)
    exit(proc.terminationStatus)
}
try? FileManager.default.removeItem(at: iconsetDir)
print("Generated \(icnsPath)")

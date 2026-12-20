// Draw the RustSpace cube at native resolution for each app icon size.
import AppKit
let folder = CommandLine.arguments[1]
try FileManager.default.createDirectory(atPath: folder, withIntermediateDirectories: true)
func draw(_ size: Int) -> Data {
    let image = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: image)!
    let transform = NSAffineTransform()
    transform.scale(by: CGFloat(size)/1024)
    transform.concat()
    let squircle = NSBezierPath(roundedRect: NSRect(x: 75, y: 75, width: 874, height: 874), xRadius: 202, yRadius: 202)
    // Use scanline colors instead of dithering large PNGs.
    if size > 64 {
        NSGraphicsContext.saveGraphicsState()
        squircle.addClip()
        NSGraphicsContext.current!.shouldAntialias = false
        for y in 0..<size {
            let f = CGFloat(y)/CGFloat(size)
            NSColor(srgbRed:0.02*f, green:0.3+0.36*f, blue:0.26+0.27*f, alpha:1).setFill()
            NSRect(x:0,y:f*1024,width:1024,height:1024/CGFloat(size)).fill()
        }
        NSGraphicsContext.restoreGraphicsState()
    } else {
        NSGradient(starting:NSColor(srgbRed:0,green:0.3,blue:0.26,alpha:1),ending:NSColor(srgbRed:0.02,green:0.66,blue:0.53,alpha:1))!.draw(in: squircle, angle: 73)
    }
    func face(_ points:[(CGFloat,CGFloat)], _ a:CGFloat) {
        let p = NSBezierPath()
        for (i,pt) in points.enumerated(){
            let q = NSPoint(x:pt.0,y:pt.1)
            if i==0 {p.move(to:q)}else{p.line(to:q)}
        }
        p.close()
        NSColor(white:1,alpha:a).setFill();p.fill()
        p.lineJoinStyle = .round;p.lineWidth = 32
        NSColor.white.setStroke();p.stroke()
    }
    face([(512,814),(779,665),(512,517),(245,665)],0.65)
    face([(245,665),(512,517),(512,210),(245,364)],0.19)
    face([(512,517),(779,665),(779,364),(512,210)],0.04)
    NSGraphicsContext.restoreGraphicsState()
    return image.representation(using:.png,properties:[:])!
}
for n in [16,32,128,256,512] {
    for s in 1...2 {
        let name = "icon_\(n)x\(n)" + (s==2 ? "@2x" : "")
        try draw(n*s).write(to: URL(fileURLWithPath: folder + "/" + name + ".png"))
    }
}
let url = URL(fileURLWithPath:"assets/icon.png")
let small = draw(64)
if (try? Data(contentsOf:url)) != small {try small.write(to:url)}

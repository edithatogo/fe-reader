import AppKit
import PDFKit
import QuickLookThumbnailing

/// QuickLookThumbnailing provider rendering the first page of a local PDF without executing active content.
public final class FeReaderThumbnailProvider: QLThumbnailProvider {
    public override func provideThumbnail(
        for request: QLFileThumbnailRequest,
        _ handler: @escaping (QLThumbnailReply?, Error?) -> Void
    ) {
        guard let pdf = PDFDocument(url: request.fileURL),
              let page = pdf.page(at: 0) else {
            handler(nil, NSError(domain: "com.edithatogo.fe-reader.thumbnail", code: 1))
            return
        }

        let targetSize = request.maximumSize
        let reply = QLThumbnailReply(contextSize: targetSize, currentContextDrawing: {
            guard let ctx = NSGraphicsContext.current?.cgContext else { return false }
            ctx.setFillColor(NSColor.white.cgColor)
            ctx.fill(CGRect(origin: .zero, size: targetSize))

            let pageBounds = page.bounds(for: .mediaBox)
            guard pageBounds.width > 0, pageBounds.height > 0 else { return false }
            let scale = min(targetSize.width / pageBounds.width, targetSize.height / pageBounds.height)
            ctx.saveGState()
            ctx.scaleBy(x: scale, y: scale)
            page.draw(with: .mediaBox, to: ctx)
            ctx.restoreGState()
            return true
        })
        handler(reply, nil)
    }
}

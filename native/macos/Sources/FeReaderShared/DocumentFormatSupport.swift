import Foundation

public enum DocumentConversionKind: String, Sendable, Equatable {
    case pdf
    case markdown
    case html
    case plainText
    case richText
    case officeWord
    case openDocument
    case webArchive
    case svg
    case image
    case unsupported

    public static func classify(fileExtension ext: String) -> DocumentConversionKind {
        switch ext.lowercased() {
        case "pdf":
            return .pdf
        case "md", "markdown", "mdown":
            return .markdown
        case "html", "htm":
            return .html
        case "txt", "log", "csv", "json", "yaml", "yml":
            return .plainText
        case "rtf", "rtfd":
            return .richText
        case "doc", "docx":
            return .officeWord
        case "odt":
            return .openDocument
        case "webarchive":
            return .webArchive
        case "svg":
            return .svg
        case "png", "jpg", "jpeg", "heic", "tiff", "tif", "webp", "gif", "bmp":
            return .image
        default:
            return .unsupported
        }
    }
}

public enum MarkdownHtmlRenderer {
    public static func escapeHTML(_ text: String) -> String {
        text
            .replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
            .replacingOccurrences(of: "\"", with: "&quot;")
    }

    public static func renderDocument(markdown: String, title: String = "Markdown Preview") -> String {
        let body = renderBody(markdown: markdown)
        let safeTitle = escapeHTML(title)
        return """
        <!doctype html>
        <html>
        <head>
        <meta charset="utf-8">
        <title>\(safeTitle)</title>
        <style>
        :root { color-scheme: light dark; }
        body { font-family: -apple-system, BlinkMacSystemFont, sans-serif; margin: 36px auto; max-width: 780px; padding: 0 20px; line-height: 1.6; font-size: 14px; }
        h1, h2, h3, h4, h5, h6 { margin-top: 1.4em; margin-bottom: 0.5em; line-height: 1.25; }
        pre { padding: 12px 14px; border-radius: 8px; background: rgba(128,128,128,0.12); overflow-x: auto; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12.5px; }
        code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; background: rgba(128,128,128,0.12); padding: 1px 4px; border-radius: 4px; font-size: 0.92em; }
        pre code { background: transparent; padding: 0; }
        blockquote { border-left: 3px solid rgba(128,128,128,0.45); margin: 1em 0; padding: 2px 14px; opacity: 0.85; }
        hr { border: 0; border-top: 1px solid rgba(128,128,128,0.3); margin: 1.5em 0; }
        </style>
        </head>
        <body>
        \(body)
        </body>
        </html>
        """
    }

    public static func renderBody(markdown: String) -> String {
        let lines = markdown.replacingOccurrences(of: "\r\n", with: "\n").components(separatedBy: "\n")
        var out: [String] = []
        var inCodeBlock = false
        var listTag: String? = nil

        func closeListIfNeeded() {
            if let tag = listTag {
                out.append("</\(tag)>")
                listTag = nil
            }
        }

        for rawLine in lines {
            let trimmed = rawLine.trimmingCharacters(in: .whitespaces)

            if trimmed.hasPrefix("```") {
                closeListIfNeeded()
                if inCodeBlock {
                    out.append("</code></pre>")
                    inCodeBlock = false
                } else {
                    out.append("<pre><code>")
                    inCodeBlock = true
                }
                continue
            }

            if inCodeBlock {
                out.append(escapeHTML(rawLine))
                continue
            }

            if trimmed.isEmpty {
                closeListIfNeeded()
                continue
            }

            if trimmed == "---" || trimmed == "***" || trimmed == "___" {
                closeListIfNeeded()
                out.append("<hr>")
                continue
            }

            if let heading = parseHeading(trimmed) {
                closeListIfNeeded()
                out.append("<h\(heading.level)>\(renderInline(heading.text))</h\(heading.level)>")
                continue
            }

            if trimmed.hasPrefix("> ") {
                closeListIfNeeded()
                let quoteText = String(trimmed.dropFirst(2))
                out.append("<blockquote><p>\(renderInline(quoteText))</p></blockquote>")
                continue
            }

            if trimmed.hasPrefix("- ") || trimmed.hasPrefix("* ") {
                if listTag != "ul" {
                    closeListIfNeeded()
                    out.append("<ul>")
                    listTag = "ul"
                }
                out.append("<li>\(renderInline(String(trimmed.dropFirst(2))))</li>")
                continue
            }

            if let ordered = parseOrderedItem(trimmed) {
                if listTag != "ol" {
                    closeListIfNeeded()
                    out.append("<ol>")
                    listTag = "ol"
                }
                out.append("<li>\(renderInline(ordered))</li>")
                continue
            }

            closeListIfNeeded()
            out.append("<p>\(renderInline(trimmed))</p>")
        }

        if inCodeBlock {
            out.append("</code></pre>")
        }
        closeListIfNeeded()
        return out.joined(separator: "\n")
    }

    private static func parseHeading(_ line: String) -> (level: Int, text: String)? {
        var level = 0
        for ch in line {
            if ch == "#" && level < 6 {
                level += 1
            } else {
                break
            }
        }
        guard level > 0, line.count > level else { return nil }
        let idx = line.index(line.startIndex, offsetBy: level)
        guard line[idx] == " " else { return nil }
        return (level, String(line[line.index(after: idx)...]))
    }

    private static func parseOrderedItem(_ line: String) -> String? {
        guard let dot = line.firstIndex(of: ".") else { return nil }
        let prefix = line[..<dot]
        guard !prefix.isEmpty, prefix.allSatisfy(\.isNumber) else { return nil }
        let afterDot = line.index(after: dot)
        guard afterDot < line.endIndex, line[afterDot] == " " else { return nil }
        return String(line[line.index(after: afterDot)...])
    }

    private static func renderInline(_ text: String) -> String {
        var result = escapeHTML(text)
        result = replaceRegex(in: result, pattern: #"`([^`]+)`"#, template: "<code>$1</code>")
        result = replaceRegex(in: result, pattern: #"\*\*([^*]+)\*\*"#, template: "<strong>$1</strong>")
        result = replaceRegex(in: result, pattern: #"\*([^*]+)\*"#, template: "<em>$1</em>")
        result = replaceRegex(in: result, pattern: #"\[([^\]]+)\]\((https?://[^)\s]+)\)"#, template: "<a href=\"$2\">$1</a>")
        return result
    }

    private static func replaceRegex(in text: String, pattern: String, template: String) -> String {
        guard let regex = try? NSRegularExpression(pattern: pattern) else { return text }
        let range = NSRange(text.startIndex..., in: text)
        return regex.stringByReplacingMatches(in: text, range: range, withTemplate: template)
    }
}

public enum LinkSafetyStatus: String, Sendable, Equatable {
    case safeHttps
    case cautionHttp
    case suspiciousScheme
    case suspiciousHost
}

public enum LinkSafetyInspector {
    public static func evaluate(urlString: String) -> LinkSafetyStatus {
        let trimmed = urlString.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let url = URL(string: trimmed), let scheme = url.scheme?.lowercased() else {
            return .suspiciousScheme
        }
        if scheme == "https" {
            let host = url.host?.lowercased() ?? ""
            if host.isEmpty || host.contains("xn--") || isIPv4Literal(host) {
                return .suspiciousHost
            }
            return .safeHttps
        }
        if scheme == "http" {
            return .cautionHttp
        }
        return .suspiciousScheme
    }

    private static func isIPv4Literal(_ host: String) -> Bool {
        let parts = host.split(separator: ".")
        guard parts.count == 4 else { return false }
        return parts.allSatisfy { Int($0).map { (0...255).contains($0) } ?? false }
    }
}

public struct LocalReviewPacket: Codable, Sendable, Equatable {
    public let documentName: String
    public let sha256Prefix: String
    public let pageCount: Int
    public let annotationCount: Int
    public let timestampIso: String

    public init(
        documentName: String,
        sha256Prefix: String,
        pageCount: Int,
        annotationCount: Int,
        timestampIso: String
    ) {
        self.documentName = documentName
        self.sha256Prefix = sha256Prefix
        self.pageCount = pageCount
        self.annotationCount = annotationCount
        self.timestampIso = timestampIso
    }
}

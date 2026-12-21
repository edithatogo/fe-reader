import AppIntents
import AppKit
#if canImport(BackgroundTasks)
import BackgroundTasks
#endif
import CoreImage
import CoreSpotlight
import CryptoKit
import CryptoTokenKit
import Foundation
#if canImport(FoundationModels)
import FoundationModels
#endif
import ImageCaptureCore
#if canImport(LinkSecurity)
import LinkSecurity
#endif
import LocalAuthentication
import Metal
#if canImport(MetalFX)
import MetalFX
#endif
import NaturalLanguage
import Network
#if canImport(PaperKit)
import PaperKit
#endif
import PDFKit
import QuickLookUI
import Security
#if canImport(SpatialPreview)
import SpatialPreview
#endif
import Speech
import SwiftUI
#if canImport(TipKit)
import TipKit
#endif
import Translation
import UniformTypeIdentifiers
import Vision
#if canImport(VisionKit)
import VisionKit
#endif
import WebKit

// MARK: - Verification

private struct VerificationOptions {
    let outputPath: String
    let fixturePath: String?
    let enabled: Bool

    static func parse(arguments: [String] = CommandLine.arguments) -> VerificationOptions {
        var outputPath = "/tmp/fe-reader-native-preview.png"
        var fixturePath: String?
        var enabled = FileManager.default.fileExists(atPath: "/tmp/fe-reader-capture-preview")
        var index = 1

        while index < arguments.count {
            switch arguments[index] {
            case "--verify-output":
                if index + 1 < arguments.count {
                    outputPath = arguments[index + 1]
                    enabled = true
                    index += 1
                }
            case "--verify-fixture":
                if index + 1 < arguments.count {
                    fixturePath = arguments[index + 1]
                    enabled = true
                    index += 1
                }
            default:
                break
            }
            index += 1
        }

        return VerificationOptions(
            outputPath: outputPath,
            fixturePath: fixturePath,
            enabled: enabled
        )
    }
}

private let verificationOptions = VerificationOptions.parse()

// MARK: - App Entry Point

@main
struct FeReaderApp: App {
    @StateObject private var appState = AppState()
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        WindowGroup("Fe Reader") {
            ShellView()
                .environmentObject(appState)
                .frame(minWidth: 1020, minHeight: 680)
                .onAppear {
                    NSWindow.allowsAutomaticWindowTabbing = true
                    AppDelegate.sharedAppState = appState
                    appState.openVerificationFixtureIfNeeded()
                    scheduleCaptureIfRequested()
                }
        }
        .commands {
            CommandGroup(after: .newItem) {
                Divider()
                Button("Open PDF…") { appState.openDocumentPicker() }
                    .keyboardShortcut("o", modifiers: .command)
                Button("Print…") { appState.printDocument() }
                    .keyboardShortcut("p", modifiers: .command)
                    .disabled(appState.document.phase != .open)
            }

            CommandMenu("View") {
                Button("Previous Page") { appState.previousPage() }
                    .keyboardShortcut(.upArrow, modifiers: [])
                    .disabled(appState.document.phase != .open)
                Button("Next Page") { appState.nextPage() }
                    .keyboardShortcut(.downArrow, modifiers: [])
                    .disabled(appState.document.phase != .open)
                Divider()
                Button("Zoom In") { appState.zoomIn() }
                    .keyboardShortcut("+", modifiers: .command)
                    .disabled(appState.document.phase != .open)
                Button("Zoom Out") { appState.zoomOut() }
                    .keyboardShortcut("-", modifiers: .command)
                    .disabled(appState.document.phase != .open)
                Button("Fit Width") { appState.fitWidth() }
                    .keyboardShortcut("9", modifiers: .command)
                    .disabled(appState.document.phase != .open)
                Button("Actual Size") { appState.actualSize() }
                    .keyboardShortcut("8", modifiers: .command)
                    .disabled(appState.document.phase != .open)
                Divider()
                Toggle("Show Inspector", isOn: $appState.showInspector)
                    .keyboardShortcut("i", modifiers: [.command, .option])
            }

            CommandMenu("Document") {
                Button("Inspect") { appState.inspectDocument() }
                    .keyboardShortcut("i", modifiers: [.command, .shift])
                    .disabled(appState.document.phase != .open)
                Button("Metadata") { appState.inspectMetadata() }
                    .disabled(appState.document.phase != .open)
                Button("Validate") { appState.validateDocument() }
                    .keyboardShortcut("v", modifiers: [.command, .shift])
                    .disabled(appState.document.phase != .open)
                Button("Accessibility Audit") { appState.auditAccessibility() }
                    .disabled(appState.document.phase != .open)
                Divider()
                Button("Plan Metadata Scrub (Read-Only)") { appState.planMetadataScrub() }
                    .disabled(appState.document.phase != .open)
            }
        }

        Settings {
            FeReaderSettingsView()
                .environmentObject(appState)
        }
    }
}

struct FeReaderSettingsView: View {
    @EnvironmentObject private var appState: AppState

    var body: some View {
        Form {
            Section("Security & Approval") {
                Toggle("Require Touch ID / Auth for Redact & Delete", isOn: $appState.requireBiometricForHighRisk)
                Toggle("Save mutations in place (with .fe-backup)", isOn: $appState.saveInPlace)
            }
            Section("System & Local Intelligence (Opt-In)") {
                Toggle("Index opened PDFs in local Spotlight", isOn: $appState.enableSpotlightIndexing)
                Toggle("Enable on-device FoundationModels summary & Q&A", isOn: $appState.enableLocalAISummary)
            }
        }
        .formStyle(.grouped)
        .frame(width: 440, height: 220)
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    static weak var sharedAppState: AppState?

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
        NSApp.registerServicesMenuSendTypes([], returnTypes: [.tiff, .png, .pdf])
        #if canImport(TipKit)
        if #available(macOS 14.0, *) {
            try? Tips.configure()
        }
        #endif
    }

    @MainActor
    @objc func validRequestor(
        forSendType sendType: NSPasteboard.PasteboardType?,
        returnType: NSPasteboard.PasteboardType?
    ) -> Any? {
        if sendType == nil,
           let returnType,
           [NSPasteboard.PasteboardType.tiff, .png, .pdf].contains(returnType) {
            return ContinuityCameraReceiver.shared
        }
        return nil
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }
}

@MainActor
final class ContinuityCameraReceiver: NSObject {
    static let shared = ContinuityCameraReceiver()

    @objc func readSelection(from pboard: NSPasteboard) -> Bool {
        if let pdfData = pboard.data(forType: .pdf),
           let doc = PDFDocument(data: pdfData) {
            return saveAndOpenScannedPDF(doc)
        }
        if let image = NSImage(pasteboard: pboard),
           let page = PDFPage(image: image) {
            let doc = PDFDocument()
            doc.insert(page, at: 0)
            return saveAndOpenScannedPDF(doc)
        }
        return false
    }

    private func saveAndOpenScannedPDF(_ doc: PDFDocument) -> Bool {
        let savePanel = NSSavePanel()
        savePanel.allowedContentTypes = [.pdf]
        savePanel.nameFieldStringValue = "Scanned-Document.pdf"
        savePanel.title = "Save Continuity Camera Scan As"
        guard savePanel.runModal() == .OK, let dest = savePanel.url else { return false }
        guard doc.write(to: dest) else { return false }
        AppDelegate.sharedAppState?.openDocument(at: dest)
        return true
    }
}

// MARK: - Models & State

enum SidebarItem: String, CaseIterable, Hashable, Identifiable {
    case reader = "Reader"
    case recent = "Recent"
    case contracts = "Safety & CLI"

    var id: String { rawValue }

    var systemImage: String {
        switch self {
        case .reader: return "doc.richtext"
        case .recent: return "clock"
        case .contracts: return "checkmark.shield"
        }
    }
}

enum ReaderFitMode: String {
    case fitWidth = "Fit"
    case manual = "Manual"
}

struct RecentDocItem: Identifiable, Hashable {
    let url: URL
    var id: String { url.path }
    var name: String { url.lastPathComponent }
}

final class DocumentState: ObservableObject {
    enum Phase: Equatable {
        case empty
        case loading
        case open
        case error(String)
    }

    @Published var phase: Phase = .empty
    @Published var fileURL: URL?
    @Published var fileName: String = "No Document"
    @Published var fileSizeBytes: Int64 = 0
    @Published var pageCount: Int = 0
    @Published var currentPageIndex: Int = 0
    @Published var pdfVersion: String = "—"
    @Published var documentHashPrefix: String?
    @Published var pdfDocument: PDFDocument?
    @Published var zoomFactor: CGFloat = 1.0
    @Published var fitMode: ReaderFitMode = .fitWidth
    @Published var searchResults: [PDFSelection] = []

    var formattedSize: String {
        guard fileSizeBytes > 0 else { return "—" }
        return ByteCountFormatter.string(fromByteCount: fileSizeBytes, countStyle: .file)
    }
}

enum NativeCliAdapter {
    static func executableURL() -> URL? {
        if let bundled = Bundle.main.url(forResource: "fe-reader", withExtension: nil),
           FileManager.default.isExecutableFile(atPath: bundled.path) {
            return bundled
        }
        let cwd = FileManager.default.currentDirectoryPath
        for rel in ["target/debug/fe-reader", "target/release/fe-reader"] {
            let candidate = URL(fileURLWithPath: cwd).appendingPathComponent(rel)
            if FileManager.default.isExecutableFile(atPath: candidate.path) {
                return candidate
            }
        }
        return nil
    }

    static func run(arguments: [String]) -> (exitCode: Int32, stdout: String, stderr: String) {
        guard let exe = executableURL() else {
            return (127, "", "fe-reader CLI binary not found")
        }
        let process = Process()
        process.executableURL = exe
        process.arguments = arguments
        let outPipe = Pipe()
        let errPipe = Pipe()
        process.standardOutput = outPipe
        process.standardError = errPipe
        do {
            try process.run()
            process.waitUntilExit()
            let out = String(data: outPipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
            let err = String(data: errPipe.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
            return (process.terminationStatus, out, err)
        } catch {
            return (1, "", error.localizedDescription)
        }
    }
}

// MARK: - Structured Diagnostic Models

struct SecurityScanReport: Codable {
    let encrypted: Bool
    let has_javascript: Bool
    let has_launch_actions: Bool
    let has_rich_media: Bool
    let has_embedded_files: Bool
    let has_xfa: Bool
    let quarantine_recommended: Bool
    let active_content_findings: [String]
}

struct OutlineNode: Codable, Identifiable {
    var id: String { "\(level)-\(title)-\(page_index ?? 9999)" }
    let title: String
    let page_index: Int?
    let level: Int
    let children: [OutlineNode]
}

struct AttachmentItem: Codable, Identifiable {
    var id: String { name + (object_id ?? "") }
    let name: String
    let object_id: String?
    let subtype: String?
    let size_bytes: Int?
}

struct OutlineAndAttachmentsReport: Codable {
    let outlines: [OutlineNode]
    let attachments: [AttachmentItem]
}

struct PdfSignatureFieldReport: Codable, Identifiable {
    var id: String { object_id }
    let object_id: String
    let signer_name: String?
    let reason: String?
    let location: String?
    let signing_time: String?
    let filter: String?
    let sub_filter: String?
    let byte_range: [UInt64]?
    let byte_range_valid: Bool
    let byte_range_covers_file_end: Bool
    let signed_bytes_sha256: String?
    let cms_pkcs7_hex: String?
}

struct PdfSignaturesReport: Codable {
    let signature_count: Int
    let all_byte_ranges_intact: Bool
    let signatures: [PdfSignatureFieldReport]
    let warnings: [String]
}

struct VerifiedSignatureDisplay: Identifiable {
    var id: String { field.object_id }
    let field: PdfSignatureFieldReport
    let cmsStatus: String
}

struct AcroFormFieldReport: Codable, Identifiable {
    var id: String { name }
    let name: String
    let field_type: String
    let value: String?
    let read_only: Bool
    let required: Bool
}

struct AcroFormReport: Codable {
    let has_acroform: Bool
    let has_xfa: Bool
    let fields: [AcroFormFieldReport]
}

struct StandardsCheckItemReport: Codable, Identifiable {
    var id: String { standard + "-" + check }
    let standard: String
    let check: String
    let passed: Bool
    let detail: String
}

struct StandardsPreflightSummaryReport: Codable {
    let pdf_version: String
    let pdfa_ready: Bool
    let pdfua_ready: Bool
    let pdfx_ready: Bool
    let is_pdf2: Bool
    let checks: [StandardsCheckItemReport]
}

struct PrepressReportDetail: Codable {
    let standards: StandardsPreflightSummaryReport?
}

struct PrepressCliOutput: Codable {
    let report: PrepressReportDetail
}

@MainActor
final class AppState: ObservableObject {
    @Published var selectedSidebar: SidebarItem? = .reader
    @Published var showInspector: Bool = true
    @Published var document = DocumentState()
    @Published var recents: [RecentDocItem] = []
    @Published var searchQuery: String = ""
    @Published var cliTitle: String = "Diagnostics"
    @Published var cliOutput: String = "Open a PDF to run local CLI inspection, accessibility audit, or plan-only workflows."
    @Published var statusText: String = "Ready"
    @Published var cliAvailable: Bool = NativeCliAdapter.executableURL() != nil || InProcessAbiBridge.isAvailable()
    @Published var isDropTargeted: Bool = false
    @Published var annotationText: String = ""
    @Published var redactionTerm: String = ""
    @Published var securityReport: SecurityScanReport?
    @Published var outlineReport: OutlineAndAttachmentsReport?
    @Published var signaturesDisplay: [VerifiedSignatureDisplay] = []
    @Published var signaturesChecked: Bool = false
    @Published var acroFormFields: [AcroFormFieldReport] = []
    @Published var formFieldEdits: [String: String] = [:]
    @Published var flattenFormOnSave: Bool = false
    @Published var formsChecked: Bool = false
    @Published var standardsSummary: StandardsPreflightSummaryReport?
    @Published var ocrText: String = ""
    @Published var saveInPlace: Bool = false
    @Published var requireBiometricForHighRisk: Bool = true
    @Published var detectedEntities: [String] = []
    @Published var detectedBarcodes: [String] = []
    @Published var enableSpotlightIndexing: Bool = false
    @Published var aiSummaryText: String = ""
    @Published var aiQuestion: String = ""
    @Published var enableLocalAISummary: Bool = false
    @Published var showTranslationSheet: Bool = false
    @Published var showPencilKitMarkup: Bool = false
    @Published var showPaperMarkup: Bool = false
    @Published var paperMarkupReceipt: String = ""
    @Published var showMarkdownPreview: Bool = false
    @Published var markdownPreviewURL: URL?
    @Published var markdownPreviewHTML: String = ""
    @Published var discoveredScanners: [String] = []
    @Published var showLiveTextSheet: Bool = false
    @Published var liveTextPageImage: NSImage?
    @Published var inspectedLinks: [(label: String, url: URL, requiresWarning: Bool)] = []
    @Published var hardwareTokenSummary: String = "Not probed"
    @Published var frontierKitSummary: String = ""
    @Published var enableLocalPeerReview: Bool = false
    @Published var receivedReviewPacketStatus: String = ""
    private var scannerBrowser: ScannerBrowserCoordinator?
    private var peerListener: NWListener?
    private var backgroundScheduler: NSBackgroundActivityScheduler?
    @Published var inProcessAbiStatus: String = InProcessAbiBridge.probeSummary()
    @Published var metalDeviceName: String = MTLCreateSystemDefaultDevice()?.name ?? "Unavailable"
    @Published var inkStrokes: [[CGPoint]] = []

    weak var pdfViewRef: PDFView?
    private var verificationOpened = false

    func openVerificationFixtureIfNeeded() {
        guard !verificationOpened, let path = verificationOptions.fixturePath else { return }
        verificationOpened = true
        openDocument(at: URL(fileURLWithPath: path))
    }

    func openDocumentPicker() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.pdf]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        if panel.runModal() == .OK, let url = panel.url {
            openDocument(at: url)
        }
    }

    func openSampleFixtureIfAvailable() {
        let cwd = FileManager.default.currentDirectoryPath
        let candidate = URL(fileURLWithPath: cwd).appendingPathComponent("fixtures/corpus/basic/text-search-fixture.pdf")
        if FileManager.default.fileExists(atPath: candidate.path) {
            openDocument(at: candidate)
        }
    }

    var sampleFixtureExists: Bool {
        let cwd = FileManager.default.currentDirectoryPath
        let candidate = URL(fileURLWithPath: cwd).appendingPathComponent("fixtures/corpus/basic/text-search-fixture.pdf")
        return FileManager.default.fileExists(atPath: candidate.path)
    }

    func openDocument(at url: URL) {
        document.phase = .loading
        statusText = "Opening \(url.lastPathComponent)…"

        guard let pdf = PDFDocument(url: url) else {
            document.phase = .error("Could not open PDF at \(url.lastPathComponent).")
            statusText = "Failed to open \(url.lastPathComponent)"
            return
        }

        let attrs = try? FileManager.default.attributesOfItem(atPath: url.path)
        let size = (attrs?[.size] as? NSNumber)?.int64Value ?? 0
        let hashHex = (try? Data(contentsOf: url)).map { data in
            SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
        }

        document.fileURL = url
        document.fileName = url.lastPathComponent
        document.fileSizeBytes = size
        document.pageCount = pdf.pageCount
        document.currentPageIndex = 0
        document.pdfVersion = "\(pdf.majorVersion).\(pdf.minorVersion)"
        document.documentHashPrefix = hashHex
        document.pdfDocument = pdf
        document.searchResults = []
        document.fitMode = .fitWidth
        document.phase = .open
        securityReport = nil
        outlineReport = nil
        signaturesDisplay = []
        signaturesChecked = false
        acroFormFields = []
        formFieldEdits = [:]
        formsChecked = false
        standardsSummary = nil
        ocrText = ""
        detectedEntities = []
        detectedBarcodes = []
        aiSummaryText = ""
        selectedSidebar = .reader
        statusText = "\(url.lastPathComponent) • \(pdf.pageCount) page\(pdf.pageCount == 1 ? "" : "s")"

        recents.removeAll { $0.url == url }
        recents.insert(RecentDocItem(url: url), at: 0)
        if recents.count > 10 {
            recents.removeLast(recents.count - 10)
        }
        NSDocumentController.shared.noteNewRecentDocumentURL(url)

        inspectDocument()
    }

    func printDocument() {
        guard let pdf = document.pdfDocument,
              let op = pdf.printOperation(for: .shared, scalingMode: .pageScaleToFit, autoRotate: true) else {
            return
        }
        op.showsPrintPanel = true
        op.showsProgressPanel = true
        op.run()
    }

    func handleDrop(providers: [NSItemProvider]) -> Bool {
        guard let provider = providers.first(where: { $0.canLoadObject(ofClass: URL.self) }) else {
            return false
        }
        _ = provider.loadObject(ofClass: URL.self) { [weak self] url, _ in
            guard let url else { return }
            Task { @MainActor [weak self] in
                let ext = url.pathExtension.lowercased()
                if ext == "md" || ext == "markdown" || ext == "mdown" {
                    self?.openMarkdownPreview(at: url)
                } else {
                    self?.openDocument(at: url)
                }
            }
        }
        return true
    }

    func previousPage() {
        pdfViewRef?.goToPreviousPage(nil)
    }

    func nextPage() {
        pdfViewRef?.goToNextPage(nil)
    }

    func zoomIn() {
        guard let view = pdfViewRef else { return }
        document.fitMode = .manual
        view.autoScales = false
        view.scaleFactor = min(view.scaleFactor * 1.25, 4.0)
        document.zoomFactor = view.scaleFactor
    }

    func zoomOut() {
        guard let view = pdfViewRef else { return }
        document.fitMode = .manual
        view.autoScales = false
        view.scaleFactor = max(view.scaleFactor / 1.25, 0.25)
        document.zoomFactor = view.scaleFactor
    }

    func fitWidth() {
        guard let view = pdfViewRef else { return }
        document.fitMode = .fitWidth
        view.autoScales = true
        document.zoomFactor = view.scaleFactor
    }

    func actualSize() {
        guard let view = pdfViewRef else { return }
        document.fitMode = .manual
        view.autoScales = false
        view.scaleFactor = 1.0
        document.zoomFactor = 1.0
    }

    func performSearch() {
        guard let doc = document.pdfDocument else { return }
        let trimmed = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else {
            document.searchResults = []
            pdfViewRef?.highlightedSelections = nil
            return
        }
        let matches = doc.findString(trimmed, withOptions: [.caseInsensitive])
        document.searchResults = matches
        pdfViewRef?.highlightedSelections = matches
        if let first = matches.first {
            pdfViewRef?.go(to: first)
        }
        statusText = "\(matches.count) match\(matches.count == 1 ? "" : "es") for “\(trimmed)”"
    }

    func jump(to selection: PDFSelection) {
        pdfViewRef?.setCurrentSelection(selection, animate: true)
        pdfViewRef?.go(to: selection)
    }

    func inspectDocument() {
        runReadOnlyCommand(title: "Inspect", command: .inspect)
    }

    func inspectMetadata() {
        runReadOnlyCommand(title: "Metadata", command: .metadata)
    }

    func validateDocument() {
        runReadOnlyCommand(title: "Lab Validate", command: .labInspect)
    }

    func auditAccessibility() {
        runReadOnlyCommand(title: "Accessibility", command: .accessibility)
    }

    func planMetadataScrub() {
        runReadOnlyCommand(title: "Metadata Scrub (Plan-Only)", command: .metadataScrubPlan)
    }

    func scanSecurityAndActiveContent() {
        guard let path = document.fileURL?.path else { return }
        cliTitle = "Security Scan"
        cliOutput = "Scanning security & active content…"
        Task.detached {
            let result = NativeCliAdapter.run(arguments: ["security-scan", path, "--json"])
            let decoded = result.stdout.data(using: .utf8).flatMap {
                try? JSONDecoder().decode(SecurityScanReport.self, from: $0)
            }
            await MainActor.run { [weak self] in
                guard let self else { return }
                self.securityReport = decoded
                self.cliOutput = result.exitCode == 0 ? result.stdout : result.stderr
            }
        }
    }

    func inspectOutlineAndAttachments() {
        guard let path = document.fileURL?.path else { return }
        cliTitle = "Outline & Attachments"
        cliOutput = "Inspecting outlines & embedded files…"
        Task.detached {
            let result = NativeCliAdapter.run(arguments: ["outline", path, "--json"])
            let decoded = result.stdout.data(using: .utf8).flatMap {
                try? JSONDecoder().decode(OutlineAndAttachmentsReport.self, from: $0)
            }
            await MainActor.run { [weak self] in
                guard let self else { return }
                self.outlineReport = decoded
                self.cliOutput = result.exitCode == 0 ? result.stdout : result.stderr
            }
        }
    }

    func jumpToPage(index: Int) {
        guard let pdfDoc = document.pdfDocument,
              index >= 0,
              index < pdfDoc.pageCount,
              let page = pdfDoc.page(at: index) else { return }
        pdfViewRef?.go(to: page)
        document.currentPageIndex = index
    }

    func recognizeTextOnCurrentPage() {
        guard let pdfDoc = document.pdfDocument,
              let page = pdfDoc.page(at: document.currentPageIndex) else { return }
        let bounds = page.bounds(for: .mediaBox)
        let scale: CGFloat = 2.0
        let targetSize = NSSize(width: max(bounds.width * scale, 600), height: max(bounds.height * scale, 800))
        let image = page.thumbnail(of: targetSize, for: .mediaBox)
        guard let cgImage = image.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
            ocrText = "Unable to rasterize page for Vision OCR."
            return
        }
        statusText = "Running on-device Vision OCR…"
        Task.detached {
            let request = VNRecognizeTextRequest()
            request.recognitionLevel = .accurate
            request.usesLanguageCorrection = true
            let handler = VNImageRequestHandler(cgImage: cgImage, options: [:])
            do {
                try handler.perform([request])
                let lines = (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }
                let text = lines.isEmpty ? "(No text recognized on this page)" : lines.joined(separator: "\n")
                await MainActor.run { [weak self] in
                    self?.ocrText = text
                    self?.statusText = "Vision OCR complete (\(lines.count) lines)"
                }
            } catch {
                await MainActor.run { [weak self] in
                    self?.ocrText = "OCR failed: \(error.localizedDescription)"
                    self?.statusText = "Vision OCR failed"
                }
            }
        }
    }

    func convertFileToPDF() {
        let openPanel = NSOpenPanel()
        var allowed: [UTType] = [.html, .plainText, .rtf, .rtfd, .webArchive, .svg, .png, .jpeg, .heic, .tiff, .gif]
        for ext in ["md", "markdown", "docx", "doc", "odt", "webp"] {
            if let ut = UTType(filenameExtension: ext) {
                allowed.append(ut)
            }
        }
        openPanel.allowedContentTypes = allowed
        openPanel.allowsMultipleSelection = false
        openPanel.title = "Select Markdown, RTF, Word, HTML, or Image File to Convert to PDF"
        guard openPanel.runModal() == .OK, let sourceURL = openPanel.url else { return }

        let savePanel = NSSavePanel()
        savePanel.allowedContentTypes = [.pdf]
        savePanel.nameFieldStringValue = sourceURL.deletingPathExtension().lastPathComponent + ".pdf"
        savePanel.title = "Save Converted PDF As"
        guard savePanel.runModal() == .OK, let destURL = savePanel.url else { return }

        let ext = sourceURL.pathExtension.lowercased()
        let imageExts: Set<String> = ["png", "jpg", "jpeg", "heic", "tiff", "tif", "webp", "gif", "bmp"]
        if imageExts.contains(ext) {
            convertImageToPDF(sourceURL: sourceURL, destURL: destURL)
            return
        }

        let htmlToRender: String?
        if ext == "html" || ext == "htm" || ext == "svg" {
            exportWebFileToPDF(fileURL: sourceURL, htmlString: nil, destURL: destURL)
            return
        } else if ext == "md" || ext == "markdown" || ext == "mdown" {
            let rawText = (try? String(contentsOf: sourceURL, encoding: .utf8)) ?? ""
            htmlToRender = Self.renderMarkdownHTML(markdown: rawText, title: sourceURL.lastPathComponent)
        } else if ["rtf", "rtfd", "doc", "docx", "odt", "webarchive"].contains(ext) {
            if let attr = try? NSAttributedString(url: sourceURL, options: [:], documentAttributes: nil),
               let htmlData = try? attr.data(
                from: NSRange(location: 0, length: attr.length),
                documentAttributes: [.documentType: NSAttributedString.DocumentType.html]
               ),
               let htmlStr = String(data: htmlData, encoding: .utf8) {
                htmlToRender = htmlStr
            } else {
                statusText = "Could not parse \(sourceURL.lastPathComponent) via NSAttributedString"
                return
            }
        } else {
            let rawText = (try? String(contentsOf: sourceURL, encoding: .utf8)) ?? ""
            let escaped = Self.escapeHTML(rawText)
            htmlToRender = """
            <!doctype html><html><head><meta charset="utf-8">
            <style>body{font-family:-apple-system,sans-serif;margin:48px;line-height:1.5;font-size:13px;white-space:pre-wrap;}</style>
            </head><body>\(escaped)</body></html>
            """
        }

        exportWebFileToPDF(fileURL: sourceURL, htmlString: htmlToRender, destURL: destURL)
    }

    private func convertImageToPDF(sourceURL: URL, destURL: URL) {
        guard let image = NSImage(contentsOf: sourceURL) else {
            statusText = "Failed to decode image \(sourceURL.lastPathComponent)"
            return
        }
        let pdf = PDFDocument()
        let bitmapReps = image.representations.compactMap { $0 as? NSBitmapImageRep }
        if bitmapReps.count > 1 {
            for (idx, rep) in bitmapReps.enumerated() {
                let pageImage = NSImage(size: rep.size)
                pageImage.addRepresentation(rep)
                if let page = PDFPage(image: pageImage) {
                    pdf.insert(page, at: idx)
                }
            }
        } else if let page = PDFPage(image: image) {
            pdf.insert(page, at: 0)
        }
        guard pdf.pageCount > 0, pdf.write(to: destURL) else {
            statusText = "Failed to save image PDF: \(destURL.lastPathComponent)"
            return
        }
        openDocument(at: destURL)
        statusText = "Converted \(sourceURL.lastPathComponent) (\(pdf.pageCount) page\(pdf.pageCount == 1 ? "" : "s")) to PDF"
    }

    private func exportWebFileToPDF(fileURL sourceURL: URL, htmlString: String?, destURL: URL) {
        statusText = "Converting \(sourceURL.lastPathComponent) via WebKit…"
        let webView = WKWebView(frame: NSRect(x: 0, y: 0, width: 612, height: 792))
        let delegate = WebKitPdfExporter { [weak self] result in
            guard let self else { return }
            switch result {
            case .success(let data):
                do {
                    try data.write(to: destURL, options: .atomic)
                    self.openDocument(at: destURL)
                    self.statusText = "Converted to \(destURL.lastPathComponent)"
                } catch {
                    self.statusText = "Failed to save PDF: \(error.localizedDescription)"
                }
            case .failure(let error):
                self.statusText = "WebKit PDF export failed: \(error.localizedDescription)"
            }
            self.activeWebExporter = nil
        }
        self.activeWebExporter = (webView, delegate)
        webView.navigationDelegate = delegate
        if let htmlString {
            webView.loadHTMLString(htmlString, baseURL: sourceURL.deletingLastPathComponent())
        } else {
            webView.loadFileURL(sourceURL, allowingReadAccessTo: sourceURL.deletingLastPathComponent())
        }
    }

    func openMarkdownPreviewPicker() {
        let panel = NSOpenPanel()
        var types: [UTType] = [.plainText]
        for ext in ["md", "markdown", "mdown"] {
            if let ut = UTType(filenameExtension: ext) {
                types.insert(ut, at: 0)
            }
        }
        panel.allowedContentTypes = types
        panel.allowsMultipleSelection = false
        panel.title = "Preview Markdown File"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        openMarkdownPreview(at: url)
    }

    func openMarkdownPreview(at url: URL) {
        guard let markdown = try? String(contentsOf: url, encoding: .utf8) else {
            statusText = "Failed to read Markdown: \(url.lastPathComponent)"
            return
        }
        markdownPreviewURL = url
        markdownPreviewHTML = Self.renderMarkdownHTML(markdown: markdown, title: url.lastPathComponent)
        showMarkdownPreview = true
        statusText = "Previewing Markdown: \(url.lastPathComponent)"
    }

    func exportMarkdownPreviewToPDF() {
        guard let sourceURL = markdownPreviewURL else { return }
        let savePanel = NSSavePanel()
        savePanel.allowedContentTypes = [.pdf]
        savePanel.nameFieldStringValue = sourceURL.deletingPathExtension().lastPathComponent + ".pdf"
        savePanel.title = "Export Markdown to PDF"
        guard savePanel.runModal() == .OK, let destURL = savePanel.url else { return }
        showMarkdownPreview = false
        exportWebFileToPDF(fileURL: sourceURL, htmlString: markdownPreviewHTML, destURL: destURL)
    }

    private static func escapeHTML(_ text: String) -> String {
        text
            .replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
            .replacingOccurrences(of: "\"", with: "&quot;")
    }

    private static func renderMarkdownHTML(markdown: String, title: String) -> String {
        let lines = markdown.replacingOccurrences(of: "\r\n", with: "\n").components(separatedBy: "\n")
        var out: [String] = []
        var inCodeBlock = false
        var listTag: String? = nil

        func closeList() {
            if let tag = listTag {
                out.append("</\(tag)>")
                listTag = nil
            }
        }

        func inlineHTML(_ text: String) -> String {
            var result = escapeHTML(text)
            for (pattern, template) in [
                (#"`([^`]+)`"#, "<code>$1</code>"),
                (#"\*\*([^*]+)\*\*"#, "<strong>$1</strong>"),
                (#"\*([^*]+)\*"#, "<em>$1</em>"),
                (#"\[([^\]]+)\]\((https?://[^)\s]+)\)"#, "<a href=\"$2\">$1</a>")
            ] {
                if let regex = try? NSRegularExpression(pattern: pattern) {
                    let range = NSRange(result.startIndex..., in: result)
                    result = regex.stringByReplacingMatches(in: result, range: range, withTemplate: template)
                }
            }
            return result
        }

        for rawLine in lines {
            let trimmed = rawLine.trimmingCharacters(in: .whitespaces)
            if trimmed.hasPrefix("```") {
                closeList()
                out.append(inCodeBlock ? "</code></pre>" : "<pre><code>")
                inCodeBlock.toggle()
                continue
            }
            if inCodeBlock {
                out.append(escapeHTML(rawLine))
                continue
            }
            if trimmed.isEmpty {
                closeList()
                continue
            }
            if trimmed == "---" || trimmed == "***" || trimmed == "___" {
                closeList()
                out.append("<hr>")
                continue
            }
            if let spaceIdx = trimmed.firstIndex(of: " "),
               trimmed[..<spaceIdx].allSatisfy({ $0 == "#" }),
               !trimmed[..<spaceIdx].isEmpty,
               trimmed[..<spaceIdx].count <= 6 {
                closeList()
                let level = trimmed[..<spaceIdx].count
                let heading = String(trimmed[trimmed.index(after: spaceIdx)...])
                out.append("<h\(level)>\(inlineHTML(heading))</h\(level)>")
                continue
            }
            if trimmed.hasPrefix("> ") {
                closeList()
                out.append("<blockquote><p>\(inlineHTML(String(trimmed.dropFirst(2))))</p></blockquote>")
                continue
            }
            if trimmed.hasPrefix("- ") || trimmed.hasPrefix("* ") {
                if listTag != "ul" {
                    closeList()
                    out.append("<ul>")
                    listTag = "ul"
                }
                out.append("<li>\(inlineHTML(String(trimmed.dropFirst(2))))</li>")
                continue
            }
            if let dotIdx = trimmed.firstIndex(of: "."),
               !trimmed[..<dotIdx].isEmpty,
               trimmed[..<dotIdx].allSatisfy(\.isNumber),
               trimmed.index(after: dotIdx) < trimmed.endIndex,
               trimmed[trimmed.index(after: dotIdx)] == " " {
                if listTag != "ol" {
                    closeList()
                    out.append("<ol>")
                    listTag = "ol"
                }
                out.append("<li>\(inlineHTML(String(trimmed[trimmed.index(dotIdx, offsetBy: 2)...])))</li>")
                continue
            }
            closeList()
            out.append("<p>\(inlineHTML(trimmed))</p>")
        }
        if inCodeBlock { out.append("</code></pre>") }
        closeList()
        return """
        <!doctype html><html><head><meta charset="utf-8"><title>\(escapeHTML(title))</title>
        <style>:root{color-scheme:light dark;}body{font-family:-apple-system,sans-serif;margin:36px auto;max-width:760px;padding:0 20px;line-height:1.6;font-size:14px;}pre{padding:12px;border-radius:8px;background:rgba(128,128,128,0.12);overflow-x:auto;}code{font-family:ui-monospace,Menlo,monospace;background:rgba(128,128,128,0.12);padding:1px 4px;border-radius:4px;}pre code{background:transparent;padding:0;}blockquote{border-left:3px solid rgba(128,128,128,0.45);margin:1em 0;padding:2px 14px;opacity:0.85;}</style>
        </head><body>\(out.joined(separator: "\n"))</body></html>
        """
    }

    var activeWebExporter: (WKWebView, WebKitPdfExporter)?

    func inspectPrepress() {
        guard let path = document.fileURL?.path else { return }
        cliTitle = "Prepress & Standards"
        cliOutput = "Running prepress & PDF/A·UA·X·2.0 structural checks…"
        Task.detached {
            let result = NativeCliAdapter.run(arguments: ["prepress", path, "--json"])
            let decoded = result.stdout.data(using: .utf8).flatMap {
                try? JSONDecoder().decode(PrepressCliOutput.self, from: $0)
            }
            await MainActor.run { [weak self] in
                guard let self else { return }
                self.standardsSummary = decoded?.report.standards
                self.cliOutput = result.exitCode == 0 ? result.stdout : result.stderr
            }
        }
    }

    func inspectFormFields() {
        guard let path = document.fileURL?.path else { return }
        cliTitle = "AcroForm Fields"
        cliOutput = "Inspecting AcroForm fields…"
        Task.detached {
            let result = NativeCliAdapter.run(arguments: ["form-fields", path, "--json"])
            let decoded = result.stdout.data(using: .utf8).flatMap {
                try? JSONDecoder().decode(AcroFormReport.self, from: $0)
            }
            await MainActor.run { [weak self] in
                guard let self else { return }
                let fields = decoded?.fields ?? []
                self.acroFormFields = fields
                self.formFieldEdits = Dictionary(
                    uniqueKeysWithValues: fields.map { ($0.name, $0.value ?? "") }
                )
                self.formsChecked = true
                self.cliOutput = result.exitCode == 0 ? result.stdout : result.stderr
                self.statusText = "Forms: \(fields.count) field(s)"
            }
        }
    }

    func saveFilledForm() {
        let updates = acroFormFields.compactMap { field -> (String, String)? in
            guard !field.read_only else { return nil }
            let val = formFieldEdits[field.name] ?? ""
            return (field.name, val)
        }
        guard !updates.isEmpty else { return }
        let flatten = flattenFormOnSave
        runApprovedMutation(
            title: flatten ? "Fill & Flatten Form" : "Fill Form",
            suggestedSuffix: "-filled.pdf"
        ) { inputPath, outputPath in
            var args = ["form-fill", inputPath, "--output", outputPath]
            for (k, v) in updates {
                args.append(contentsOf: ["--field", "\(k)=\(v)"])
            }
            if flatten {
                args.append("--flatten")
            }
            args.append(contentsOf: ["--approval-token", "macos-ui-approved", "--json"])
            return args
        }
    }

    func extractAttachment(named name: String) {
        guard let path = document.fileURL?.path else { return }
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.title = "Extract '\(name)' to Folder"
        guard panel.runModal() == .OK, let dirURL = panel.url else { return }
        let outDir = dirURL.path
        cliTitle = "Extract Attachment"
        cliOutput = "Extracting \(name)…"
        Task.detached {
            let result = NativeCliAdapter.run(arguments: [
                "extract-attachment", path,
                "--name", name,
                "--out-dir", outDir,
                "--approval-token", "macos-ui-approved",
                "--json"
            ])
            await MainActor.run { [weak self] in
                guard let self else { return }
                self.cliOutput = result.exitCode == 0 ? result.stdout : result.stderr
                if result.exitCode == 0 {
                    self.statusText = "Extracted \(name) to \(dirURL.lastPathComponent)"
                }
            }
        }
    }

    func inspectSignatures() {
        guard let url = document.fileURL else { return }
        let path = url.path
        cliTitle = "Signatures"
        cliOutput = "Inspecting digital signatures & CMS trust…"
        Task.detached {
            let result = NativeCliAdapter.run(arguments: ["signatures", path, "--json"])
            let decoded = result.stdout.data(using: .utf8).flatMap {
                try? JSONDecoder().decode(PdfSignaturesReport.self, from: $0)
            }
            let fileData = try? Data(contentsOf: url)
            let verified: [VerifiedSignatureDisplay] = (decoded?.signatures ?? []).map { sig in
                let status = MacOSCMSVerifier.verify(field: sig, pdfData: fileData)
                return VerifiedSignatureDisplay(field: sig, cmsStatus: status)
            }
            await MainActor.run { [weak self] in
                guard let self else { return }
                self.signaturesDisplay = verified
                self.signaturesChecked = true
                self.cliOutput = result.exitCode == 0 ? result.stdout : result.stderr
                self.statusText = "Signatures: \(verified.count) found"
            }
        }
    }

    func rotateCurrentPage90() {
        let pageIdx = document.currentPageIndex
        runApprovedMutation(
            title: "Rotate Page \(pageIdx + 1) +90°",
            suggestedSuffix: "-rotated.pdf"
        ) { inputPath, outputPath in
            [
                "page-ops", inputPath,
                "--output", outputPath,
                "--rotate", "\(pageIdx):90",
                "--approval-token", "macos-ui-approved",
                "--json"
            ]
        }
    }

    func deleteCurrentPage() {
        let pageIdx = document.currentPageIndex
        authenticateHighRiskIfRequired(reason: "Approve deleting page \(pageIdx + 1)") { [weak self] in
            self?.runApprovedMutation(
                title: "Delete Page \(pageIdx + 1)",
                suggestedSuffix: "-trimmed.pdf"
            ) { inputPath, outputPath in
                [
                    "page-ops", inputPath,
                    "--output", outputPath,
                    "--delete", "\(pageIdx)",
                    "--approval-token", "macos-ui-approved",
                    "--json"
                ]
            }
        }
    }

    func addNoteAnnotation() {
        let note = annotationText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !note.isEmpty else { return }
        let pageIdx = document.currentPageIndex
        runApprovedMutation(
            title: "Add Note (Page \(pageIdx + 1))",
            suggestedSuffix: "-annotated.pdf"
        ) { inputPath, outputPath in
            [
                "annotate", inputPath,
                "--output", outputPath,
                "--page", "\(pageIdx)",
                "--subtype", "Text",
                "--contents", note,
                "--approval-token", "macos-ui-approved",
                "--json"
            ]
        }
    }

    func commitPaperMarkup(markupData: Data, bounds: CGRect, callout: String) {
        guard let url = document.fileURL else { return }
        let plan: MarkupPatchPlan
        do {
            plan = try MarkupPatchPlan.draft(
                documentPath: url.path,
                pageIndex: document.currentPageIndex,
                rect: MarkupRect(
                    x1: Double(bounds.minX),
                    y1: Double(bounds.minY),
                    x2: Double(bounds.maxX),
                    y2: Double(bounds.maxY)
                ),
                contents: callout,
                markupData: markupData
            )
        } catch {
            statusText = "PaperKit plan rejected: \(error)"
            return
        }

        let alert = NSAlert()
        alert.messageText = "Commit PaperKit Markup?"
        alert.informativeText = """
        Plan \(plan.planId)
        The markup is reviewed before apply. A new PDF copy is created and an audit receipt is \
        verified before the result is opened.
        """
        alert.addButton(withTitle: "Commit Plan")
        alert.addButton(withTitle: "Cancel")
        guard alert.runModal() == .alertFirstButtonReturn else { return }

        let outputURL = url.deletingLastPathComponent()
            .appendingPathComponent("\(url.deletingPathExtension().lastPathComponent)-markup-\(Int(Date().timeIntervalSince1970)).pdf")
        cliTitle = "PaperKit Markup"
        cliOutput = "Applying approved plan \(plan.planId)…"
        statusText = "Applying PaperKit markup through PatchPlan -> Apply -> Verify -> AuditReceipt…"
        Task.detached {
            do {
                let commit = try MarkupCommitCoordinator.commit(
                    plan: plan,
                    outputPath: outputURL.path,
                    approvalToken: plan.planId,
                    markupData: markupData,
                    runner: { arguments in
                        let result = NativeCliAdapter.run(arguments: arguments)
                        return MarkupCommandResult(
                            exitCode: result.exitCode,
                            stdout: result.stdout,
                            stderr: result.stderr
                        )
                    }
                )
                await MainActor.run { [weak self] in
                    guard let self else { return }
                    self.paperMarkupReceipt = commit.receipt.receiptId
                    self.cliOutput = commit.stdout
                    self.openDocument(at: outputURL)
                    self.statusText = "PaperKit markup verified • receipt \(commit.receipt.receiptId)"
                }
            } catch {
                await MainActor.run { [weak self] in
                    guard let self else { return }
                    self.cliOutput = "PaperKit commit failed: \(error)"
                    self.statusText = "PaperKit markup was not applied"
                }
            }
        }
    }

    func optimizeCurrentPDF() {
        runApprovedMutation(
            title: "Optimize PDF",
            suggestedSuffix: "-optimized.pdf"
        ) { inputPath, outputPath in
            [
                "optimize", inputPath,
                "--level", "size-optimise",
                "--out", outputPath,
                "--approval-token", "macos-ui-approved",
                "--json"
            ]
        }
    }

    func redactLiteralTerm() {
        let term = redactionTerm.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !term.isEmpty else { return }
        authenticateHighRiskIfRequired(reason: "Approve sanitizing redaction of '\(term)'") { [weak self] in
            self?.runApprovedMutation(
                title: "Sanitizing Redaction",
                suggestedSuffix: "-redacted.pdf"
            ) { inputPath, outputPath in
                [
                    "redact", inputPath,
                    "--output", outputPath,
                    "--term", term,
                    "--scrub-metadata",
                    "--approval-token", "macos-ui-approved",
                    "--json"
                ]
            }
        }
    }

    private func authenticateHighRiskIfRequired(reason: String, onApproved: @escaping @MainActor () -> Void) {
        guard requireBiometricForHighRisk else {
            onApproved()
            return
        }
        let context = LAContext()
        var authError: NSError?
        guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &authError) else {
            onApproved()
            return
        }
        context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason) { success, error in
            Task { @MainActor in
                if success {
                    onApproved()
                } else {
                    self.statusText = "Authentication cancelled: \(error?.localizedDescription ?? "denied")"
                }
            }
        }
    }

    func scanEntitiesOnCurrentPage() {
        guard let pdf = document.pdfDocument,
              let page = pdf.page(at: document.currentPageIndex),
              let text = page.string, !text.isEmpty else {
            detectedEntities = []
            statusText = "No text on current page for NaturalLanguage scan"
            return
        }
        let tagger = NLTagger(tagSchemes: [.nameType])
        tagger.string = text
        var found: [String] = []
        var seen = Set<String>()
        let options: NLTagger.Options = [.omitPunctuation, .omitWhitespace, .joinNames]
        tagger.enumerateTags(in: text.startIndex..<text.endIndex, unit: .word, scheme: .nameType, options: options) { tag, range in
            if let tag, tag == .personalName || tag == .organizationName || tag == .placeName {
                let entity = String(text[range]).trimmingCharacters(in: .whitespacesAndNewlines)
                if !entity.isEmpty && seen.insert(entity).inserted {
                    found.append(entity)
                }
            }
            return true
        }
        detectedEntities = found
        statusText = "NaturalLanguage found \(found.count) named entity(ies)"
    }

    func indexInSpotlightIfEnabled() {
        guard enableSpotlightIndexing, let url = document.fileURL else { return }
        let attrs = CSSearchableItemAttributeSet(contentType: .pdf)
        attrs.title = document.fileName
        attrs.contentDescription = "Local PDF (\(document.pageCount) pages, SHA-256 \(document.documentHashPrefix?.prefix(12) ?? ""))"
        let item = CSSearchableItem(uniqueIdentifier: url.path, domainIdentifier: "com.edithatogo.fe-reader.local", attributeSet: attrs)
        CSSearchableIndex.default().indexSearchableItems([item]) { [weak self] error in
            Task { @MainActor in
                if let error {
                    self?.statusText = "Spotlight index error: \(error.localizedDescription)"
                } else {
                    self?.statusText = "Indexed \(url.lastPathComponent) in local Spotlight"
                }
            }
        }
    }

    func previewInQuickLook(url: URL? = nil) {
        guard let targetURL = url ?? document.fileURL else { return }
        QuickLookCoordinator.shared.preview(url: targetURL)
    }

    func scanBarcodesOnCurrentPage() {
        guard let pdf = document.pdfDocument,
              let page = pdf.page(at: document.currentPageIndex) else {
            detectedBarcodes = []
            statusText = "Open a PDF to scan barcodes"
            return
        }
        let thumb = page.thumbnail(of: CGSize(width: 1400, height: 1800), for: .mediaBox)
        guard let cgImage = thumb.cgImage(forProposedRect: nil, context: nil, hints: nil) else {
            statusText = "Failed to rasterize page for barcode scan"
            return
        }
        statusText = "Scanning barcodes via Vision…"
        Task.detached(priority: .userInitiated) {
            let request = VNDetectBarcodesRequest()
            let handler = VNImageRequestHandler(cgImage: cgImage, options: [:])
            do {
                try handler.perform([request])
                let payloads = (request.results ?? []).compactMap { obs -> String? in
                    guard let value = obs.payloadStringValue, !value.isEmpty else { return nil }
                    return "[\(obs.symbology.rawValue)] \(value)"
                }
                await MainActor.run { [weak self] in
                    self?.detectedBarcodes = payloads
                    self?.statusText = payloads.isEmpty
                        ? "Vision found 0 barcodes on current page"
                        : "Vision found \(payloads.count) barcode(s)"
                }
            } catch {
                await MainActor.run { [weak self] in
                    self?.statusText = "Barcode scan failed: \(error.localizedDescription)"
                }
            }
        }
    }

    func deskewScanImageToPDF() {
        let openPanel = NSOpenPanel()
        openPanel.allowedContentTypes = [.png, .jpeg, .heic, .tiff]
        openPanel.allowsMultipleSelection = false
        openPanel.title = "Select Photographed Document or Receipt to Deskew → PDF"
        guard openPanel.runModal() == .OK, let sourceURL = openPanel.url else { return }

        let savePanel = NSSavePanel()
        savePanel.allowedContentTypes = [.pdf]
        savePanel.nameFieldStringValue = sourceURL.deletingPathExtension().lastPathComponent + "-deskewed.pdf"
        savePanel.title = "Save Deskewed PDF As"
        guard savePanel.runModal() == .OK, let destURL = savePanel.url else { return }

        guard let ciInput = CIImage(contentsOf: sourceURL) else {
            statusText = "Failed to load image for deskew"
            return
        }
        statusText = "Detecting document edges via Vision…"
        Task.detached(priority: .userInitiated) {
            let request = VNDetectDocumentSegmentationRequest()
            let handler = VNImageRequestHandler(ciImage: ciInput, options: [:])
            var outputCI = ciInput
            var corrected = false
            do {
                try handler.perform([request])
                if let obs = request.results?.first {
                    let extent = ciInput.extent
                    func pt(_ p: CGPoint) -> CIVector {
                        CIVector(x: extent.origin.x + p.x * extent.width, y: extent.origin.y + p.y * extent.height)
                    }
                    if let filter = CIFilter(name: "CIPerspectiveCorrection") {
                        filter.setValue(ciInput, forKey: kCIInputImageKey)
                        filter.setValue(pt(obs.topLeft), forKey: "inputTopLeft")
                        filter.setValue(pt(obs.topRight), forKey: "inputTopRight")
                        filter.setValue(pt(obs.bottomRight), forKey: "inputBottomRight")
                        filter.setValue(pt(obs.bottomLeft), forKey: "inputBottomLeft")
                        if let result = filter.outputImage {
                            outputCI = result
                            corrected = true
                        }
                    }
                }
            } catch {
                // Fall back to uncropped image if segmentation fails.
            }

            let context = CIContext()
            let finalCG = context.createCGImage(outputCI, from: outputCI.extent)
            let didCorrect = corrected
            let saved = await MainActor.run { () -> Bool in
                guard let cgOut = finalCG else {
                    return false
                }
                let nsImg = NSImage(cgImage: cgOut, size: NSSize(width: cgOut.width, height: cgOut.height))
                let pdf = PDFDocument()
                guard let page = PDFPage(image: nsImg) else { return false }
                pdf.insert(page, at: 0)
                guard pdf.write(to: destURL) else { return false }
                self.openDocument(at: destURL)
                self.statusText = didCorrect
                    ? "Deskewed & saved \(destURL.lastPathComponent)"
                    : "Saved \(destURL.lastPathComponent) (no document quad detected)"
                return true
            }
            if !saved {
                await MainActor.run { [weak self] in
                    self?.statusText = "Failed to save deskewed PDF"
                }
            }
        }
    }

    func analyzeCurrentPageLiveText() {
        guard let pdf = document.pdfDocument,
              let page = pdf.page(at: document.currentPageIndex) else {
            statusText = "Open a PDF to use VisionKit Live Text"
            return
        }
        liveTextPageImage = page.thumbnail(of: CGSize(width: 1400, height: 1800), for: .mediaBox)
        showLiveTextSheet = true
        statusText = "Opened VisionKit Live Text preview"
    }

    func discoverScanners() {
        if scannerBrowser == nil {
            scannerBrowser = ScannerBrowserCoordinator(
                onUpdate: { [weak self] names in
                    Task { @MainActor [weak self] in
                        self?.discoveredScanners = names
                        self?.statusText = names.isEmpty
                            ? "ImageCaptureCore: scanning for USB/network scanners…"
                            : "ImageCaptureCore found \(names.count) scanner(s)"
                    }
                },
                onScanFile: { [weak self] scannedURL in
                    Task { @MainActor [weak self] in
                        guard let self else { return }
                        if scannedURL.pathExtension.lowercased() == "pdf" {
                            self.openDocument(at: scannedURL)
                        } else {
                            let destURL = FileManager.default.temporaryDirectory
                                .appendingPathComponent(scannedURL.deletingPathExtension().lastPathComponent + "-scan.pdf")
                            self.convertImageToPDF(sourceURL: scannedURL, destURL: destURL)
                        }
                    }
                },
                onStatus: { [weak self] msg in
                    Task { @MainActor [weak self] in
                        self?.statusText = msg
                    }
                }
            )
        }
        scannerBrowser?.start()
    }

    func scanFromScanner(named name: String) {
        scannerBrowser?.requestScan(deviceName: name)
    }

    func inspectExternalLinksOnCurrentPage() {
        guard let pdf = document.pdfDocument,
              let page = pdf.page(at: document.currentPageIndex) else {
            inspectedLinks = []
            statusText = "Open a PDF to inspect external links"
            return
        }
        var results: [(label: String, url: URL, requiresWarning: Bool)] = []
        for annotation in page.annotations {
            if let urlAction = annotation.action as? PDFActionURL, let url = urlAction.url {
                let raw = url.absoluteString
                let scheme = url.scheme?.lowercased() ?? ""
                let host = url.host?.lowercased() ?? ""
                let isIPv4 = host.split(separator: ".").count == 4 && host.split(separator: ".").allSatisfy { Int($0).map { (0...255).contains($0) } ?? false }
                let risk: String
                let warn: Bool
                if scheme == "https" && !host.isEmpty && !host.contains("xn--") && !isIPv4 {
                    risk = "SAFE"
                    warn = false
                } else if scheme == "http" {
                    risk = "CAUTION (cleartext HTTP)"
                    warn = true
                } else {
                    risk = "WARNING (suspicious scheme/host)"
                    warn = true
                }
                results.append((label: "[\(risk)] \(raw)", url: url, requiresWarning: warn))
            }
        }
        inspectedLinks = results
        statusText = results.isEmpty
            ? "No external URL annotations on current page"
            : "Inspected \(results.count) external link(s)"
    }

    func openCheckedExternalLink(_ item: (label: String, url: URL, requiresWarning: Bool)) {
        if item.requiresWarning {
            let alert = NSAlert()
            alert.messageText = "External Link Security Check"
            alert.informativeText = "This PDF link may be unsafe (\(item.label)). Open in default browser?"
            alert.alertStyle = .warning
            alert.addButton(withTitle: "Cancel")
            alert.addButton(withTitle: "Open Anyway")
            guard alert.runModal() == .alertSecondButtonReturn else {
                statusText = "Blocked external link: \(item.url.absoluteString)"
                return
            }
        }
        NSWorkspace.shared.open(item.url)
        statusText = "Opened external link: \(item.url.absoluteString)"
    }

    func probeHardwareTokens() {
        let watcher = TKTokenWatcher()
        let tokens = watcher.tokenIDs
        let query: [String: Any] = [
            kSecClass as String: kSecClassIdentity,
            kSecReturnAttributes as String: true,
            kSecMatchLimit as String: kSecMatchLimitAll
        ]
        var rawResult: CFTypeRef?
        var hardwareIdentityCount = 0
        if SecItemCopyMatching(query as CFDictionary, &rawResult) == errSecSuccess,
           let items = rawResult as? [[String: Any]] {
            hardwareIdentityCount = items.filter { ($0[kSecAttrTokenID as String] as? String) != nil }.count
        }
        hardwareTokenSummary = tokens.isEmpty && hardwareIdentityCount == 0
            ? "0 hardware tokens (PIV/smartcard) connected"
            : "\(tokens.count) token(s), \(hardwareIdentityCount) hardware identity(ies)"
        statusText = "CryptoTokenKit: \(hardwareTokenSummary)"
    }

    func scheduleBackgroundMaintenance() {
        let lowPower = ProcessInfo.processInfo.isLowPowerModeEnabled
        let thermal = ProcessInfo.processInfo.thermalState
        if lowPower || thermal == .serious || thermal == .critical {
            statusText = "Deferred background maintenance (Low Power: \(lowPower), thermal: \(thermal.rawValue))"
            return
        }
        backgroundScheduler?.invalidate()
        let scheduler = NSBackgroundActivityScheduler(identifier: "com.edithatogo.fe-reader.offline-maintenance")
        scheduler.repeats = false
        scheduler.qualityOfService = .utility
        scheduler.schedule { [weak self] completion in
            let deferred = ProcessInfo.processInfo.isLowPowerModeEnabled
                || ProcessInfo.processInfo.thermalState == .serious
                || ProcessInfo.processInfo.thermalState == .critical
            Task { @MainActor [weak self] in
                self?.statusText = deferred
                    ? "NSBackgroundActivityScheduler deferred maintenance"
                    : "NSBackgroundActivityScheduler ran local maintenance check"
            }
            completion(deferred ? .deferred : .finished)
        }
        backgroundScheduler = scheduler
        statusText = "Scheduled NSBackgroundActivityScheduler (utility QoS, thermal nominal)"
    }

    func toggleLocalPeerReview(enabled: Bool) {
        peerListener?.cancel()
        peerListener = nil
        if enabled {
            do {
                let listener = try NWListener(using: .tcp)
                let serviceName = Host.current().localizedName ?? "Fe Reader Mac"
                listener.service = NWListener.Service(name: serviceName, type: "_fe-reader-rev._tcp")
                listener.newConnectionHandler = { [weak self] connection in
                    connection.start(queue: .main)
                    connection.receive(minimumIncompleteLength: 1, maximumLength: 65536) { [weak self] data, _, _, _ in
                        if let data,
                           let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                           let docName = obj["documentName"] as? String {
                            let pages = obj["pageCount"] as? Int ?? 0
                            Task { @MainActor [weak self] in
                                self?.receivedReviewPacketStatus = "Received review packet: \(docName) (\(pages)p)"
                                self?.statusText = "Network: received review packet for \(docName)"
                            }
                        }
                        connection.cancel()
                    }
                }
                listener.start(queue: .main)
                peerListener = listener
                statusText = "Network Bonjour: advertising local review session"
            } catch {
                enableLocalPeerReview = false
                statusText = "Network peer review failed: \(error.localizedDescription)"
            }
        } else {
            statusText = "Network Bonjour: local peer review stopped"
        }
    }

    func probeFrontierCapabilities() {
        var caps: [String] = []
        let speechOK = SFSpeechRecognizer()?.isAvailable ?? false
        caps.append("Speech:\(speechOK ? "ready" : "unavailable")")
        #if canImport(MetalFX)
        caps.append("MetalFX:linked")
        #else
        caps.append("MetalFX:unavailable")
        #endif
        #if canImport(PaperKit)
        caps.append("PaperKit:linked")
        #else
        caps.append("PaperKit:unavailable")
        #endif
        #if canImport(LinkSecurity)
        caps.append("LinkSecurity:linked")
        #else
        caps.append("LinkSecurity:local-fallback")
        #endif
        #if canImport(SpatialPreview)
        caps.append("SpatialPreview:linked")
        #else
        caps.append("SpatialPreview:unavailable")
        #endif
        frontierKitSummary = caps.joined(separator: " • ")
        statusText = "Probed macOS frontier kit capabilities"
    }

    func ensureReceiptKeyInKeychain() {
        switch KeychainSigningKeyStore.loadOrCreateHexKey() {
        case .success(let hexPrefix):
            statusText = "Keychain Ed25519 key ready (\(hexPrefix)…)"
        case .failure(let msg):
            statusText = "Keychain unavailable: \(msg)"
        }
    }

    func summarizeCurrentPageLocally() {
        guard enableLocalAISummary else {
            aiSummaryText = "Enable opt-in on-device summary first."
            return
        }
        guard let pdf = document.pdfDocument,
              let page = pdf.page(at: document.currentPageIndex),
              let text = page.string, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            aiSummaryText = "No extractable text on current page."
            return
        }
        #if canImport(FoundationModels)
        if #available(macOS 26.0, *) {
            aiSummaryText = "Summarizing on-device via FoundationModels…"
            let snippet = String(text.prefix(4000))
            Task {
                do {
                    let session = LanguageModelSession()
                    let response = try await session.respond(to: "Summarize this PDF page concisely in 3 bullet points:\n\n\(snippet)")
                    await MainActor.run {
                        self.aiSummaryText = response.content
                    }
                } catch {
                    await MainActor.run {
                        self.aiSummaryText = "FoundationModels unavailable on this hardware/runtime: \(error.localizedDescription)"
                    }
                }
            }
            return
        }
        #endif
        aiSummaryText = "FoundationModels is not available on this macOS version."
    }

    func askDocumentLocally() {
        let q = aiQuestion.trimmingCharacters(in: .whitespacesAndNewlines)
        guard enableLocalAISummary, !q.isEmpty else { return }
        guard let pdf = document.pdfDocument,
              let page = pdf.page(at: document.currentPageIndex) else { return }
        let pageText = (page.string?.isEmpty == false ? page.string! : ocrText)
        guard !pageText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            aiSummaryText = "No text on current page. Run OCR first for scanned pages."
            return
        }
        #if canImport(FoundationModels)
        if #available(macOS 26.0, *) {
            aiSummaryText = "Answering on-device with citations…"
            let snippet = String(pageText.prefix(4000))
            Task {
                do {
                    let session = LanguageModelSession()
                    let reply = try await session.respond(
                        to: "Answer the question using ONLY the provided page text and include short verbatim quotes as citations.\n\nQuestion: \(q)\n\nPage Text:\n\(snippet)",
                        generating: LocalPdfQaResponse.self
                    )
                    let c = reply.content
                    let formatted = c.answer + (c.citations.isEmpty ? "" : "\n\nCitations:\n• " + c.citations.joined(separator: "\n• "))
                    await MainActor.run {
                        self.aiSummaryText = formatted
                    }
                } catch {
                    await MainActor.run {
                        self.aiSummaryText = "FoundationModels Q&A failed: \(error.localizedDescription)"
                    }
                }
            }
            return
        }
        #endif
        aiSummaryText = "FoundationModels is not available on this macOS version."
    }

    func makeSearchablePDF() {
        guard let pdf = document.pdfDocument, let inputURL = document.fileURL else { return }
        let savePanel = NSSavePanel()
        savePanel.allowedContentTypes = [.pdf]
        savePanel.nameFieldStringValue = inputURL.deletingPathExtension().lastPathComponent + "-searchable.pdf"
        savePanel.title = "Save Searchable PDF As"
        guard savePanel.runModal() == .OK, let destURL = savePanel.url else { return }

        statusText = "Building searchable PDF via Vision + CoreGraphics…"
        let pageCount = pdf.pageCount
        Task.detached {
            let outData = NSMutableData()
            guard let consumer = CGDataConsumer(data: outData as CFMutableData),
                  let ctx = CGContext(consumer: consumer, mediaBox: nil, nil) else {
                await MainActor.run { self.statusText = "Failed to create CGPDFContext" }
                return
            }

            for idx in 0..<pageCount {
                guard let page = pdf.page(at: idx) else { continue }
                var box = page.bounds(for: .mediaBox)
                ctx.beginPage(mediaBox: &box)
                ctx.saveGState()
                page.draw(with: .mediaBox, to: ctx)
                ctx.restoreGState()

                let scale: CGFloat = 2.0
                let thumb = page.thumbnail(
                    of: NSSize(width: max(box.width * scale, 600), height: max(box.height * scale, 800)),
                    for: .mediaBox
                )
                if let cgImage = thumb.cgImage(forProposedRect: nil, context: nil, hints: nil) {
                    let req = VNRecognizeTextRequest()
                    req.recognitionLevel = .accurate
                    req.usesLanguageCorrection = true
                    let handler = VNImageRequestHandler(cgImage: cgImage, options: [:])
                    try? handler.perform([req])
                    for obs in req.results ?? [] {
                        guard let cand = obs.topCandidates(1).first else { continue }
                        let bb = obs.boundingBox
                        let x = box.origin.x + bb.origin.x * box.width
                        let y = box.origin.y + bb.origin.y * box.height
                        let fontSize = max(bb.height * box.height * 0.85, 6.0)
                        ctx.saveGState()
                        ctx.setTextDrawingMode(.invisible)
                        let attrs: [NSAttributedString.Key: Any] = [
                            .font: NSFont.systemFont(ofSize: fontSize),
                        ]
                        let line = CTLineCreateWithAttributedString(NSAttributedString(string: cand.string, attributes: attrs))
                        ctx.textPosition = CGPoint(x: x, y: y)
                        CTLineDraw(line, ctx)
                        ctx.restoreGState()
                    }
                }
                ctx.endPage()
            }
            ctx.closePDF()

            do {
                try (outData as Data).write(to: destURL, options: .atomic)
                await MainActor.run { [weak self] in
                    self?.openDocument(at: destURL)
                    self?.statusText = "Saved searchable PDF: \(destURL.lastPathComponent)"
                }
            } catch {
                await MainActor.run { [weak self] in
                    self?.statusText = "Failed to save searchable PDF: \(error.localizedDescription)"
                }
            }
        }
    }

    func probeKeychainSigningIdentities() {
        authenticateHighRiskIfRequired(reason: "Inspect local Keychain signing identities") { [weak self] in
            let identities = KeychainCmsSigner.availableIdentityNames()
            self?.statusText = identities.isEmpty
                ? "No local Keychain signing identities found"
                : "Keychain identities: \(identities.joined(separator: ", "))"
        }
    }

    func signCurrentPDFWithKeychain() {
        guard let inputURL = document.fileURL else { return }
        authenticateHighRiskIfRequired(reason: "Sign PDF with local Keychain certificate") { [weak self] in
            guard let self else { return }
            guard let (identity, signerName) = KeychainCmsSigner.firstIdentity() else {
                self.statusText = "No signing identity found in Keychain"
                return
            }
            let savePanel = NSSavePanel()
            savePanel.allowedContentTypes = [.pdf]
            savePanel.nameFieldStringValue = inputURL.deletingPathExtension().lastPathComponent + "-signed.pdf"
            savePanel.title = "Save Keychain-Signed PDF Copy As"
            guard savePanel.runModal() == .OK, let destURL = savePanel.url else { return }

            let tempPrepared = FileManager.default.temporaryDirectory
                .appendingPathComponent("fe-sig-prep-\(UUID().uuidString).pdf")
            self.cliTitle = "Keychain PDF Sign"
            self.cliOutput = "Preparing incremental /ByteRange signature…"

            Task.detached {
                defer { try? FileManager.default.removeItem(at: tempPrepared) }
                guard let inputData = try? Data(contentsOf: inputURL) else {
                    await MainActor.run {
                        self.cliOutput = "Could not read input PDF for signing"
                    }
                    return
                }
                let inputSha256 = SHA256.hash(data: inputData).map { String(format: "%02x", $0) }.joined()
                let preparePlanId = "macos-sign-prepare-\(UUID().uuidString)"
                let prepRes = NativeCliAdapter.run(arguments: [
                    "sign-prepare", inputURL.path,
                    "--out", tempPrepared.path,
                    "--signer", signerName,
                    "--reason", "Signed locally via macOS Keychain",
                    "--plan-id", preparePlanId,
                    "--expected-sha256", inputSha256,
                    "--approval-token", "macos-ui-approved",
                    "--json"
                ])
                guard prepRes.exitCode == 0,
                      let prepData = prepRes.stdout.data(using: .utf8),
                      let envelope = try? JSONDecoder().decode(SignatureApplyEnvelope.self, from: prepData),
                      let prep = envelope.prepared,
                      let signedBytes = KeychainCmsSigner.decodeHex(prep.signed_data_hex) else {
                    await MainActor.run {
                        self.cliOutput = prepRes.stderr.isEmpty ? "sign-prepare failed" : prepRes.stderr
                    }
                    return
                }
                do {
                    let cmsDer = try KeychainCmsSigner.signDetached(data: signedBytes, identity: identity)
                    let cmsHex = cmsDer.map { String(format: "%02x", $0) }.joined()
                    let brArg = prep.byte_range.map(String.init).joined(separator: ",")
                    guard let preparedData = try? Data(contentsOf: tempPrepared) else {
                        await MainActor.run {
                            self.cliOutput = "Could not read prepared PDF for signature finalization"
                        }
                        return
                    }
                    let preparedSha256 = SHA256.hash(data: preparedData).map { String(format: "%02x", $0) }.joined()
                    let finalizePlanId = "macos-sign-finalize-\(UUID().uuidString)"
                    let finRes = NativeCliAdapter.run(arguments: [
                        "sign-finalize", tempPrepared.path,
                        "--out", destURL.path,
                        "--byte-range", brArg,
                        "--cms-hex", cmsHex,
                        "--plan-id", finalizePlanId,
                        "--expected-sha256", preparedSha256,
                        "--approval-token", "macos-ui-approved",
                        "--json"
                    ])
                    await MainActor.run {
                        if finRes.exitCode == 0 {
                            self.cliOutput = finRes.stdout
                            self.openDocument(at: destURL)
                            self.inspectSignatures()
                            self.statusText = "Signed with \(signerName)"
                        } else {
                            self.cliOutput = finRes.stderr
                        }
                    }
                } catch {
                    await MainActor.run {
                        self.cliOutput = "CMS signing failed: \(error.localizedDescription)"
                    }
                }
            }
        }
    }
    private func runApprovedMutation(
        title: String,
        suggestedSuffix: String,
        args: @escaping (String, String) -> [String]
    ) {
        guard let inputURL = document.fileURL else { return }
        let inputPath = inputURL.path
        let outputURL: URL
        let stagingURL: URL?

        if saveInPlace {
            outputURL = inputURL
            stagingURL = FileManager.default.temporaryDirectory
                .appendingPathComponent("fe-save-\(UUID().uuidString).pdf")
        } else {
            let savePanel = NSSavePanel()
            savePanel.allowedContentTypes = [.pdf]
            let base = inputURL.deletingPathExtension().lastPathComponent
            savePanel.nameFieldStringValue = base + suggestedSuffix
            savePanel.title = "\(title) — Save Copy As"
            guard savePanel.runModal() == .OK, let chosen = savePanel.url else { return }
            outputURL = chosen
            stagingURL = nil
        }

        let cliDestPath = (stagingURL ?? outputURL).path
        var finalArgs = args(inputPath, cliDestPath)
        if case .success(let keyHex) = KeychainSigningKeyStore.loadOrCreateFullHexKey() {
            finalArgs.append(contentsOf: ["--sign-key-hex", keyHex])
        }
        cliTitle = title
        cliOutput = "Applying \(title.lowercased())…"
        Task.detached {
            let result = NativeCliAdapter.run(arguments: finalArgs)
            await MainActor.run { [weak self] in
                guard let self else { return }
                if result.exitCode == 0 {
                    if let staged = stagingURL {
                        do {
                            _ = try FileManager.default.replaceItemAt(
                                outputURL,
                                withItemAt: staged,
                                backupItemName: inputURL.lastPathComponent + ".fe-backup",
                                options: .usingNewMetadataOnly
                            )
                        } catch {
                            self.cliOutput = "In-place replace failed: \(error.localizedDescription)"
                            return
                        }
                    }
                    self.cliOutput = result.stdout
                    self.openDocument(at: outputURL)
                    self.statusText = "\(title) saved to \(outputURL.lastPathComponent)"
                } else {
                    if let staged = stagingURL {
                        try? FileManager.default.removeItem(at: staged)
                    }
                    self.cliOutput = result.stderr.isEmpty ? "Exit \(result.exitCode)" : result.stderr
                }
            }
        }
    }

    private func runReadOnlyCommand(title: String, command: InProcessAbiBridge.ReadOnlyCommand) {
        guard let path = document.fileURL?.path else { return }
        cliTitle = title
        cliOutput = "Running \(title.lowercased())…"
        Task.detached {
            if let result = InProcessAbiBridge.runReadOnly(command, path: path) {
                await MainActor.run { [weak self] in
                    guard let self else { return }
                    self.cliOutput = result.status == 0
                        ? result.stdout
                        : (result.stderr.isEmpty ? "Exit \(result.status)" : result.stderr)
                    self.statusText = "\(title) completed in-process"
                }
                return
            }
            let result = NativeCliAdapter.run(arguments: command.legacyArguments(path: path))
            await MainActor.run { [weak self] in
                guard let self else { return }
                self.cliOutput = result.exitCode == 0
                    ? result.stdout
                    : (result.stderr.isEmpty ? "Exit \(result.exitCode)" : result.stderr)
                self.statusText = "\(title) completed via CLI fallback"
            }
        }
    }

    private func runCli(title: String, args: @escaping (String) -> [String]) {
        guard let path = document.fileURL?.path else { return }
        cliTitle = title
        cliOutput = "Running fe-reader \(title.lowercased())…"
        Task.detached {
            let result = NativeCliAdapter.run(arguments: args(path))
            await MainActor.run { [weak self] in
                guard let self else { return }
                self.cliOutput = result.exitCode == 0
                    ? result.stdout
                    : (result.stderr.isEmpty ? "Exit \(result.exitCode)" : result.stderr)
            }
        }
    }
}

// MARK: - Native macOS SwiftUI Shell

struct ShellView: View {
    @EnvironmentObject private var appState: AppState

    var body: some View {
        NavigationSplitView {
            SidebarView()
                .navigationSplitViewColumnWidth(min: 200, ideal: 230, max: 300)
        } detail: {
            DetailWorkspaceView()
        }
        .inspector(isPresented: $appState.showInspector) {
            InspectorPanel()
                .inspectorColumnWidth(min: 260, ideal: 310, max: 400)
        }
        .searchable(text: $appState.searchQuery, placement: .toolbar, prompt: "Search in PDF")
        .onSubmit(of: .search) {
            appState.performSearch()
        }
        .toolbar {
            ToolbarItemGroup(placement: .navigation) {
                Button {
                    appState.openDocumentPicker()
                } label: {
                    Label("Open", systemImage: "folder")
                }
                .help("Open a local PDF (Cmd+O)")
            }

            ToolbarItemGroup(placement: .principal) {
                Button {
                    appState.previousPage()
                } label: {
                    Label("Previous Page", systemImage: "chevron.up")
                }
                .disabled(appState.document.phase != .open)

                Button {
                    appState.nextPage()
                } label: {
                    Label("Next Page", systemImage: "chevron.down")
                }
                .disabled(appState.document.phase != .open)

                Divider()

                Button {
                    appState.zoomOut()
                } label: {
                    Label("Zoom Out", systemImage: "minus.magnifyingglass")
                }
                .disabled(appState.document.phase != .open)

                Button {
                    appState.fitWidth()
                } label: {
                    Label("Fit", systemImage: "arrow.up.left.and.arrow.down.right")
                }
                .disabled(appState.document.phase != .open)

                Button {
                    appState.zoomIn()
                } label: {
                    Label("Zoom In", systemImage: "plus.magnifyingglass")
                }
                .disabled(appState.document.phase != .open)
            }

            ToolbarItemGroup(placement: .primaryAction) {
                Button {
                    appState.showInspector.toggle()
                } label: {
                    Label("Inspector", systemImage: "sidebar.right")
                }
                .help("Toggle Inspector (Opt+Cmd+I)")
            }
        }
    }
}

struct SidebarView: View {
    @EnvironmentObject private var appState: AppState

    var body: some View {
        List(selection: $appState.selectedSidebar) {
            Section("Workspace") {
                ForEach(SidebarItem.allCases) { item in
                    Label(item.rawValue, systemImage: item.systemImage)
                        .tag(item)
                }
            }

            if !appState.recents.isEmpty {
                Section("Recent") {
                    ForEach(appState.recents) { item in
                        Button {
                            appState.openDocument(at: item.url)
                        } label: {
                            Label(item.name, systemImage: "doc.text")
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            if appState.document.phase == .open, let pdfView = appState.pdfViewRef {
                Section("Thumbnails") {
                    PDFThumbnailRepresentable(pdfView: pdfView)
                        .frame(minHeight: 260)
                }
            }
        }
        .listStyle(.sidebar)
    }
}

struct DetailWorkspaceView: View {
    @EnvironmentObject private var appState: AppState

    var body: some View {
        Group {
            switch appState.selectedSidebar ?? .reader {
            case .reader:
                ReaderStageView()
            case .recent:
                RecentDocumentsView()
            case .contracts:
                ContractsSafetyView()
            }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            StatusFooterView()
        }
    }
}

struct ReaderStageView: View {
    @EnvironmentObject private var appState: AppState

    var body: some View {
        Group {
            switch appState.document.phase {
            case .empty:
                ContentUnavailableView {
                    Label("Open a PDF Document", systemImage: "doc.richtext")
                } description: {
                    Text("Drop a local PDF here or choose a file. All inspection runs locally with read-only defaults.")
                } actions: {
                    HStack(spacing: 12) {
                        Button("Open PDF…") {
                            appState.openDocumentPicker()
                        }
                        .buttonStyle(.borderedProminent)

                        if appState.sampleFixtureExists {
                            Button("Open Sample Fixture") {
                                appState.openSampleFixtureIfAvailable()
                            }
                            .buttonStyle(.bordered)
                        }
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            case .loading:
                ProgressView("Loading PDF…")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            case .open:
                if let pdf = appState.document.pdfDocument {
                    PDFReaderRepresentable(pdfDocument: pdf, appState: appState)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            case .error(let message):
                ContentUnavailableView {
                    Label("Could Not Open PDF", systemImage: "exclamationmark.triangle")
                } description: {
                    Text(message)
                } actions: {
                    Button("Choose Another PDF…") {
                        appState.openDocumentPicker()
                    }
                    .buttonStyle(.borderedProminent)
                }
            }
        }
        .overlay {
            if appState.isDropTargeted {
                RoundedRectangle(cornerRadius: 12)
                    .strokeBorder(Color.accentColor, style: StrokeStyle(lineWidth: 2, dash: [8, 6]))
                    .padding(12)
            }
        }
        .onDrop(of: [UTType.fileURL], isTargeted: $appState.isDropTargeted) { providers in
            appState.handleDrop(providers: providers)
        }
    }
}

struct RecentDocumentsView: View {
    @EnvironmentObject private var appState: AppState

    var body: some View {
        if appState.recents.isEmpty {
            ContentUnavailableView(
                "No Recent Documents",
                systemImage: "clock",
                description: Text("Documents you open locally appear here for quick access.")
            )
        } else {
            List(appState.recents) { item in
                HStack {
                    Label(item.name, systemImage: "doc.richtext")
                    Spacer()
                    Text(item.url.deletingLastPathComponent().path)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                    Button("Open") {
                        appState.openDocument(at: item.url)
                    }
                    .buttonStyle(.bordered)
                }
            }
        }
    }
}

struct ContractsSafetyView: View {
    @EnvironmentObject private var appState: AppState

    var body: some View {
        Form {
            Section("Execution Guarantees") {
                LabeledContent("Architecture", value: "Pure Rust core + PDFKit native shell")
                LabeledContent("Automation Default", value: "Read-only / plan-only")
                LabeledContent("Mutation Pipeline", value: "Intent -> Plan -> Policy -> Apply -> Verify -> Receipt")
                LabeledContent("CLI Status", value: appState.cliAvailable ? "Bundled fe-reader ready" : "CLI not found")
                LabeledContent("In-Process C ABI", value: appState.inProcessAbiStatus)
                LabeledContent("Metal Device", value: appState.metalDeviceName)
            }
        }
        .formStyle(.grouped)
    }
}

struct InspectorPanel: View {
    @EnvironmentObject private var appState: AppState

    var body: some View {
        Form {
            Section("Document") {
                LabeledContent("Name", value: appState.document.fileName)
                LabeledContent("Size", value: appState.document.formattedSize)
                LabeledContent("Pages", value: appState.document.pageCount > 0 ? "\(appState.document.pageCount)" : "—")
                LabeledContent("PDF Version", value: appState.document.pdfVersion)
                if let hash = appState.document.documentHashPrefix {
                    LabeledContent("SHA-256") {
                        Text(String(hash.prefix(16)) + "…")
                            .font(.caption.monospaced())
                            .textSelection(.enabled)
                    }
                }
            }

            if !appState.document.searchResults.isEmpty {
                Section("Search Matches (\(appState.document.searchResults.count))") {
                    ForEach(Array(appState.document.searchResults.prefix(25).enumerated()), id: \.offset) { idx, sel in
                        let matchText: String = sel.string ?? ""
                        Button {
                            appState.jump(to: sel)
                        } label: {
                            Text("Match \(idx + 1): \(matchText)")
                                .lineLimit(1)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }

            Section("Actions (Local CLI)") {
                HStack {
                    Button("Inspect") { appState.inspectDocument() }
                    Button("Metadata") { appState.inspectMetadata() }
                }
                .disabled(appState.document.phase != .open)

                HStack {
                    Button("Validate") { appState.validateDocument() }
                    Button("Accessibility") { appState.auditAccessibility() }
                }
                .disabled(appState.document.phase != .open)

                HStack {
                    Button("Security Scan") { appState.scanSecurityAndActiveContent() }
                    Button("Outline") { appState.inspectOutlineAndAttachments() }
                }
                .disabled(appState.document.phase != .open)

                HStack {
                    Button("Prepress") { appState.inspectPrepress() }
                    Button("Signatures") { appState.inspectSignatures() }
                    Button("Forms") { appState.inspectFormFields() }
                    Button("Plan Scrub") { appState.planMetadataScrub() }
                }
                .disabled(appState.document.phase != .open)
            }

            Section("Document Mutations") {
                Toggle("Save in place (with .fe-backup)", isOn: $appState.saveInPlace)
                    .font(.caption)

                HStack {
                    Button("Rotate +90°") { appState.rotateCurrentPage90() }
                    Button("Delete Page") { appState.deleteCurrentPage() }
                        .disabled(appState.document.pageCount <= 1)
                    Button("Optimize…") { appState.optimizeCurrentPDF() }
                }
                .disabled(appState.document.phase != .open)

                HStack {
                    TextField("Note text", text: $appState.annotationText)
                    Button("Add Note") { appState.addNoteAnnotation() }
                        .disabled(appState.annotationText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
                .disabled(appState.document.phase != .open)

                HStack {
                    TextField("Term to redact", text: $appState.redactionTerm)
                    Button("Redact") { appState.redactLiteralTerm() }
                        .disabled(appState.redactionTerm.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                }
                .disabled(appState.document.phase != .open)
            }

            Section("macOS Vision OCR & Conversion") {
                #if canImport(TipKit)
                if #available(macOS 14.0, *) {
                    TipView(MarkdownAndDeskewTip())
                }
                #endif
                if #available(macOS 14.4, *) {
                    HStack {
                        Button("OCR Current Page") { appState.recognizeTextOnCurrentPage() }
                            .disabled(appState.document.phase != .open)
                        Button("Make Searchable PDF…") { appState.makeSearchablePDF() }
                            .disabled(appState.document.phase != .open)
                        Button("Translate…") { appState.showTranslationSheet = true }
                            .disabled(appState.document.phase != .open && appState.ocrText.isEmpty)
                    }
                    .translationPresentation(
                        isPresented: $appState.showTranslationSheet,
                        text: appState.ocrText.isEmpty
                            ? (appState.document.pdfDocument?.page(at: appState.document.currentPageIndex)?.string ?? "")
                            : appState.ocrText
                    )
                } else {
                    HStack {
                        Button("OCR Current Page") { appState.recognizeTextOnCurrentPage() }
                            .disabled(appState.document.phase != .open)
                        Button("Make Searchable PDF…") { appState.makeSearchablePDF() }
                            .disabled(appState.document.phase != .open)
                    }
                }
                HStack {
                    Button("Import → PDF…") { appState.convertFileToPDF() }
                        .accessibilityIdentifier("fe.reader.importToPdf")
                    Button("Deskew Scan…") { appState.deskewScanImageToPDF() }
                        .accessibilityIdentifier("fe.reader.deskewScan")
                    Button("Markdown…") { appState.openMarkdownPreviewPicker() }
                        .accessibilityIdentifier("fe.reader.markdownPreview")
                        .sheet(isPresented: $appState.showMarkdownPreview) {
                            MarkdownPreviewSheet(appState: appState)
                        }
                }
                HStack {
                    Button("Barcodes") { appState.scanBarcodesOnCurrentPage() }
                        .disabled(appState.document.phase != .open)
                    Button("Live Text") { appState.analyzeCurrentPageLiveText() }
                        .disabled(appState.document.phase != .open)
                        .sheet(isPresented: $appState.showLiveTextSheet) {
                            LiveTextPreviewSheet(appState: appState)
                        }
                    Button("Scanners") { appState.discoverScanners() }
                        .accessibilityIdentifier("fe.reader.discoverScanners")
                }
                if !appState.discoveredScanners.isEmpty {
                    ForEach(appState.discoveredScanners, id: \.self) { name in
                        Button("Scan from \(name)") {
                            appState.scanFromScanner(named: name)
                        }
                        .font(.caption)
                        .buttonStyle(.link)
                    }
                }
                Button("PencilKit Markup…") { appState.showPencilKitMarkup = true }
                    .disabled(appState.document.phase != .open)
                    .sheet(isPresented: $appState.showPencilKitMarkup) {
                        PencilKitMarkupSheet(isPresented: $appState.showPencilKitMarkup)
                    }
                #if canImport(PaperKit)
                if #available(macOS 26.0, *) {
                    Button("PaperKit Vector Markup…") { appState.showPaperMarkup = true }
                        .disabled(appState.document.phase != .open)
                        .accessibilityIdentifier("fe.reader.paperkit.open")
                        .sheet(isPresented: $appState.showPaperMarkup) {
                            PaperMarkupEditorSheet(
                                appState: appState,
                                isPresented: $appState.showPaperMarkup
                            )
                        }
                }
                #endif
                if !appState.ocrText.isEmpty {
                    ScrollView {
                        Text(appState.ocrText)
                            .font(.caption)
                            .textSelection(.enabled)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .frame(minHeight: 70, maxHeight: 140)
                }
            }

            Section("macOS Intelligence, Security & System") {
                Toggle("Touch ID / Auth for Redact & Delete", isOn: $appState.requireBiometricForHighRisk)
                    .font(.caption)
                Toggle("Opt-in Local Spotlight Index", isOn: $appState.enableSpotlightIndexing)
                    .font(.caption)
                    .onChange(of: appState.enableSpotlightIndexing) { _, enabled in
                        if enabled { appState.indexInSpotlightIfEnabled() }
                    }
                HStack {
                    Button("NER Scan") { appState.scanEntitiesOnCurrentPage() }
                        .disabled(appState.document.phase != .open)
                    Button("Quick Look") { appState.previewInQuickLook() }
                        .disabled(appState.document.phase != .open)
                    Button("Keychain Key") { appState.ensureReceiptKeyInKeychain() }
                }
                HStack {
                    Button("Inspect Links") { appState.inspectExternalLinksOnCurrentPage() }
                        .disabled(appState.document.phase != .open)
                        .accessibilityIdentifier("fe.reader.inspectLinks")
                    Button("Tokens (PIV)") { appState.probeHardwareTokens() }
                        .accessibilityIdentifier("fe.reader.probeTokens")
                    Button("Bg Budget") { appState.scheduleBackgroundMaintenance() }
                        .accessibilityIdentifier("fe.reader.bgBudget")
                }
                if !appState.inspectedLinks.isEmpty {
                    ForEach(Array(appState.inspectedLinks.prefix(8).enumerated()), id: \.offset) { _, link in
                        Button(link.label) {
                            appState.openCheckedExternalLink(link)
                        }
                        .font(.caption)
                        .buttonStyle(.link)
                    }
                }
                Text("Tokens: \(appState.hardwareTokenSummary)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Toggle("Opt-in Local Peer Review (Network)", isOn: $appState.enableLocalPeerReview)
                    .font(.caption)
                    .onChange(of: appState.enableLocalPeerReview) { _, enabled in
                        appState.toggleLocalPeerReview(enabled: enabled)
                    }
                if !appState.receivedReviewPacketStatus.isEmpty {
                    Text(appState.receivedReviewPacketStatus)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                HStack {
                    Button("Probe Frontier Kits") { appState.probeFrontierCapabilities() }
                }
                if !appState.frontierKitSummary.isEmpty {
                    Text(appState.frontierKitSummary)
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                if !appState.detectedBarcodes.isEmpty {
                    ForEach(appState.detectedBarcodes.prefix(10), id: \.self) { code in
                        Text("Barcode: \(code)")
                            .font(.caption)
                            .textSelection(.enabled)
                    }
                }
                if !appState.detectedEntities.isEmpty {
                    ForEach(appState.detectedEntities.prefix(10), id: \.self) { entity in
                        Button("Redact candidate: \(entity)") {
                            appState.redactionTerm = entity
                        }
                        .font(.caption)
                        .buttonStyle(.link)
                    }
                }
                Toggle("Opt-in On-Device AI Summary", isOn: $appState.enableLocalAISummary)
                    .font(.caption)
                if appState.enableLocalAISummary {
                    Button("Summarize Page Locally") { appState.summarizeCurrentPageLocally() }
                        .disabled(appState.document.phase != .open)
                    HStack {
                        TextField("Ask about current page…", text: $appState.aiQuestion)
                        Button("Ask") { appState.askDocumentLocally() }
                            .disabled(appState.document.phase != .open || appState.aiQuestion.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    }
                    if !appState.aiSummaryText.isEmpty {
                        Text(appState.aiSummaryText)
                            .font(.caption)
                            .textSelection(.enabled)
                    }
                }
                HStack {
                    Button("Keychain Signing IDs") { appState.probeKeychainSigningIdentities() }
                    Button("Sign PDF…") { appState.signCurrentPDFWithKeychain() }
                        .disabled(appState.document.phase != .open)
                }
            }

            if let sec = appState.securityReport {
                Section("Security Summary") {
                    LabeledContent("Encrypted", value: sec.encrypted ? "Yes" : "No")
                    LabeledContent("JavaScript", value: sec.has_javascript ? "Detected" : "None")
                    LabeledContent("Launch Actions", value: sec.has_launch_actions ? "Detected" : "None")
                    LabeledContent("Quarantine", value: sec.quarantine_recommended ? "Recommended" : "Clean")
                }
            }

            if appState.signaturesChecked {
                Section("Digital Signatures (\(appState.signaturesDisplay.count))") {
                    if appState.signaturesDisplay.isEmpty {
                        Text("No PDF digital signatures found.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    } else {
                        ForEach(appState.signaturesDisplay) { item in
                            VStack(alignment: .leading, spacing: 2) {
                                Text(item.field.signer_name ?? "Signature \(item.field.object_id)")
                                    .font(.caption.bold())
                                if let reason = item.field.reason {
                                    Text("Reason: \(reason)")
                                        .font(.caption2)
                                }
                                Text("ByteRange: \(item.field.byte_range_covers_file_end ? "Covers EOF" : (item.field.byte_range_valid ? "Trailing edits detected" : "Invalid"))")
                                    .font(.caption2)
                                Text("macOS CMS: \(item.cmsStatus)")
                                    .font(.caption2)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }

            if let std = appState.standardsSummary {
                Section("Standards Preflight (v\(std.pdf_version))") {
                    ForEach(std.checks) { item in
                        HStack {
                            Image(systemName: item.passed ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                                .foregroundStyle(item.passed ? .green : .orange)
                            VStack(alignment: .leading) {
                                Text("\(item.standard): \(item.check)")
                                    .font(.caption.bold())
                                Text(item.detail)
                                    .font(.caption2)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            }

            if appState.formsChecked {
                Section("AcroForm Fields (\(appState.acroFormFields.count))") {
                    if appState.acroFormFields.isEmpty {
                        Text("No AcroForm fields found.")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    } else {
                        ForEach(appState.acroFormFields) { field in
                            HStack {
                                Text(field.name)
                                    .font(.caption)
                                TextField("Value", text: Binding(
                                    get: { appState.formFieldEdits[field.name] ?? "" },
                                    set: { appState.formFieldEdits[field.name] = $0 }
                                ))
                                .disabled(field.read_only)
                            }
                        }
                        Toggle("Flatten form on save", isOn: $appState.flattenFormOnSave)
                            .font(.caption)
                        Button("Save Filled Form…") { appState.saveFilledForm() }
                    }
                }
            }

            if let outline = appState.outlineReport, (!outline.outlines.isEmpty || !outline.attachments.isEmpty) {
                Section("Bookmarks & Attachments") {
                    ForEach(outline.outlines) { item in
                        Button {
                            if let idx = item.page_index {
                                appState.jumpToPage(index: idx)
                            }
                        } label: {
                            HStack {
                                Text(item.title)
                                Spacer()
                                if let idx = item.page_index {
                                    Text("p.\(idx + 1)")
                                        .foregroundStyle(.secondary)
                                }
                            }
                        }
                        .buttonStyle(.plain)
                    }
                    ForEach(outline.attachments) { file in
                        HStack {
                            LabeledContent("Attachment", value: file.name)
                            Button("Extract…") {
                                appState.extractAttachment(named: file.name)
                            }
                            .font(.caption)
                        }
                    }
                }
            }

            Section(appState.cliTitle) {
                ScrollView {
                    Text(appState.cliOutput)
                        .font(.caption.monospaced())
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(minHeight: 140, maxHeight: 260)
            }
        }
        .formStyle(.grouped)
    }
}

struct StatusFooterView: View {
    @EnvironmentObject private var appState: AppState

    var body: some View {
        HStack(spacing: 12) {
            Text(appState.statusText)
                .lineLimit(1)
            Spacer()
            if appState.document.phase == .open {
                Text("Page \(appState.document.currentPageIndex + 1) of \(max(appState.document.pageCount, 1))")
                Text("\(Int((appState.document.zoomFactor * 100).rounded()))%")
            }
            Text(appState.cliAvailable ? "CLI ready" : "CLI missing")
        }
        .font(.caption)
        .foregroundStyle(.secondary)
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
        .background(.bar)
        .overlay(alignment: .top) { Divider() }
    }
}

final class WebKitPdfExporter: NSObject, WKNavigationDelegate {
    private let completion: (Result<Data, Error>) -> Void

    init(completion: @escaping (Result<Data, Error>) -> Void) {
        self.completion = completion
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        let config = WKPDFConfiguration()
        webView.createPDF(configuration: config) { [completion] result in
            DispatchQueue.main.async {
                completion(result)
            }
        }
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        DispatchQueue.main.async { [completion] in
            completion(.failure(error))
        }
    }
}

// MARK: - Keychain, CMS Verification, QuickLook & AppIntents

enum MacOSCMSVerifier {
    static func verify(field: PdfSignatureFieldReport, pdfData: Data?) -> String {
        guard let hex = field.cms_pkcs7_hex, let cmsData = decodeHex(hex) else {
            return "No CMS payload"
        }
        var decoder: CMSDecoder?
        let createStatus = CMSDecoderCreate(&decoder)
        guard createStatus == errSecSuccess, let decoder else {
            return "CMSDecoderCreate failed (\(createStatus))"
        }
        let updateStatus = cmsData.withUnsafeBytes { buf -> OSStatus in
            guard let base = buf.baseAddress else { return errSecParam }
            return CMSDecoderUpdateMessage(decoder, base, buf.count)
        }
        guard updateStatus == errSecSuccess else {
            return "Malformed CMS (\(updateStatus))"
        }
        if let br = field.byte_range, br.count == 4, let pdfData, field.byte_range_valid {
            let end1 = Int(br[0] + br[1])
            let off2 = Int(br[2])
            let end2 = Int(br[2] + br[3])
            if end2 <= pdfData.count {
                var detached = Data()
                detached.append(pdfData[Int(br[0])..<end1])
                detached.append(pdfData[off2..<end2])
                _ = CMSDecoderSetDetachedContent(decoder, detached as CFData)
            }
        }
        let finStatus = CMSDecoderFinalizeMessage(decoder)
        guard finStatus == errSecSuccess else {
            return "CMS finalize failed (\(finStatus))"
        }
        var numSigners: Int = 0
        _ = CMSDecoderGetNumSigners(decoder, &numSigners)
        guard numSigners > 0 else {
            return "No CMS signers"
        }
        var signerStatus: CMSSignerStatus = .unsigned
        var trust: SecTrust?
        var verifyResult: OSStatus = errSecSuccess
        let policy = SecPolicyCreateBasicX509()
        let copyStatus = CMSDecoderCopySignerStatus(decoder, 0, policy, false, &signerStatus, &trust, &verifyResult)
        guard copyStatus == errSecSuccess else {
            return "Signer status error (\(copyStatus))"
        }
        switch signerStatus {
        case .valid:
            return "Valid (\(numSigners) signer)"
        case .needsDetachedContent:
            return "Needs detached content"
        case .invalidSignature:
            return "Invalid signature"
        case .invalidCert:
            return "Invalid/untrusted certificate"
        case .invalidIndex:
            return "Invalid signer index"
        case .unsigned:
            return "Unsigned"
        @unknown default:
            return "Unknown status (\(signerStatus.rawValue))"
        }
    }

    private static func decodeHex(_ hex: String) -> Data? {
        let chars = Array(hex.utf8)
        guard chars.count % 2 == 0 else { return nil }
        var data = Data(capacity: chars.count / 2)
        var i = 0
        while i < chars.count {
            let pair = String(bytes: [chars[i], chars[i + 1]], encoding: .ascii) ?? ""
            guard let byte = UInt8(pair, radix: 16) else { return nil }
            data.append(byte)
            i += 2
        }
        return data
    }
}

enum KeychainSigningKeyStore {
    private static let service = "com.edithatogo.fe-reader.receipt-signing"
    private static let account = "ed25519-local"

    static func loadOrCreateHexKey() -> Result<String, Error> {
        loadOrCreateFullHexKey().map { String($0.prefix(12)) }
    }

    static func loadOrCreateFullHexKey() -> Result<String, Error> {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        var result: AnyObject?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecSuccess, let data = result as? Data {
            return .success(data.map { String(format: "%02x", $0) }.joined())
        }
        var bytes = [UInt8](repeating: 0, count: 32)
        let rng = SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes)
        guard rng == errSecSuccess else {
            return .failure(NSError(domain: NSOSStatusErrorDomain, code: Int(rng)))
        }
        let keyData = Data(bytes)
        let addQuery: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecValueData as String: keyData,
        ]
        let addStatus = SecItemAdd(addQuery as CFDictionary, nil)
        guard addStatus == errSecSuccess else {
            return .failure(NSError(domain: NSOSStatusErrorDomain, code: Int(addStatus)))
        }
        return .success(keyData.map { String(format: "%02x", $0) }.joined())
    }
}

enum InProcessAbiBridge {
    private typealias VersionFn = @convention(c) () -> UInt32
    private typealias PathJsonFn = @convention(c) (
        UnsafePointer<CChar>?,
        UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>?
    ) -> Int32
    private typealias ScrubJsonFn = @convention(c) (
        UnsafePointer<CChar>?,
        UnsafePointer<CChar>?,
        UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>?
    ) -> Int32
    private typealias StringFreeFn = @convention(c) (UnsafeMutablePointer<CChar>?) -> Void

    enum ReadOnlyCommand: String {
        case inspect
        case metadata
        case labInspect = "lab-inspect"
        case accessibility
        case metadataScrubPlan = "metadata-scrub-plan"

        var symbolName: String {
            switch self {
            case .inspect: "fe_reader_c_abi_inspect_json"
            case .metadata: "fe_reader_c_abi_metadata_json"
            case .labInspect: "fe_reader_c_abi_lab_inspect_json"
            case .accessibility: "fe_reader_c_abi_accessibility_json"
            case .metadataScrubPlan: "fe_reader_c_abi_metadata_scrub_plan_json"
            }
        }

        func legacyArguments(path: String, profile: String = "clean-share") -> [String] {
            switch self {
            case .inspect: ["inspect", path, "--json"]
            case .metadata: ["metadata", path, "--json"]
            case .labInspect: ["lab", "inspect", path, "--json"]
            case .accessibility: ["accessibility", path, "--json"]
            case .metadataScrubPlan: ["metadata-scrub", path, "--profile", profile, "--plan-only", "--json"]
            }
        }
    }

    struct ReadOnlyResult {
        let status: Int32
        let stdout: String
        let stderr: String
    }

    private static var candidateLibraries: [String] {
        [
            Bundle.main.path(forResource: "libfe_reader_c_abi", ofType: "dylib"),
            FileManager.default.currentDirectoryPath + "/target/debug/libfe_reader_c_abi.dylib",
            FileManager.default.currentDirectoryPath + "/target/release/libfe_reader_c_abi.dylib",
        ].compactMap { $0 }
    }

    static func probeSummary() -> String {
        for path in candidateLibraries where FileManager.default.fileExists(atPath: path) {
            guard let handle = dlopen(path, RTLD_NOW) else { continue }
            defer { dlclose(handle) }
            if let sym = dlsym(handle, "fe_reader_c_abi_version_major"),
               let minSym = dlsym(handle, "fe_reader_c_abi_version_minor") {
                let maj = unsafeBitCast(sym, to: VersionFn.self)()
                let min = unsafeBitCast(minSym, to: VersionFn.self)()
                return "Loaded v\(maj).\(min) (in-process)"
            }
        }
        return "CLI fallback (dylib not built)"
    }

    static func isAvailable() -> Bool {
        for path in candidateLibraries where FileManager.default.fileExists(atPath: path) {
            guard let handle = dlopen(path, RTLD_NOW) else { continue }
            defer { dlclose(handle) }
            if dlsym(handle, "fe_reader_c_abi_inspect_json") != nil {
                return true
            }
        }
        return false
    }

    /// Runs a read-only or plan-only command through `fe_reader_c_abi`.
    /// Returns nil when the dylib is unavailable so callers can fall back to the bundled CLI.
    static func runReadOnly(
        _ command: ReadOnlyCommand,
        path: String,
        profile: String = "clean-share"
    ) -> ReadOnlyResult? {
        for libraryPath in candidateLibraries where FileManager.default.fileExists(atPath: libraryPath) {
            guard let handle = dlopen(libraryPath, RTLD_NOW) else { continue }
            defer { dlclose(handle) }
            guard let symbol = dlsym(handle, command.symbolName),
                  let freeSymbol = dlsym(handle, "fe_reader_c_abi_string_free") else {
                continue
            }
            let freeString = unsafeBitCast(freeSymbol, to: StringFreeFn.self)
            let out = UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>.allocate(capacity: 1)
            out.initialize(to: nil)
            defer {
                out.deinitialize(count: 1)
                out.deallocate()
            }

            let status: Int32
            switch command {
            case .metadataScrubPlan:
                let function = unsafeBitCast(symbol, to: ScrubJsonFn.self)
                status = path.withCString { pathPtr in
                    profile.withCString { profilePtr in
                        function(pathPtr, profilePtr, out)
                    }
                }
            default:
                let function = unsafeBitCast(symbol, to: PathJsonFn.self)
                status = path.withCString { pathPtr in
                    function(pathPtr, out)
                }
            }

            let text: String
            if let raw = out.pointee {
                text = String(cString: raw)
                freeString(raw)
            } else {
                text = ""
            }
            return ReadOnlyResult(
                status: status,
                stdout: status == 0 ? text : "",
                stderr: status == 0 ? "" : text
            )
        }
        return nil
    }
}

final class ScannerBrowserCoordinator: NSObject, ICDeviceBrowserDelegate, ICScannerDeviceDelegate {
    private let browser = ICDeviceBrowser()
    private let onUpdate: ([String]) -> Void
    private let onScanFile: (URL) -> Void
    private let onStatus: (String) -> Void
    private var devicesByName: [String: ICScannerDevice] = [:]
    private var pendingScanDeviceName: String?

    init(
        onUpdate: @escaping ([String]) -> Void,
        onScanFile: @escaping (URL) -> Void,
        onStatus: @escaping (String) -> Void
    ) {
        self.onUpdate = onUpdate
        self.onScanFile = onScanFile
        self.onStatus = onStatus
        super.init()
        browser.delegate = self
        browser.browsedDeviceTypeMask = ICDeviceTypeMask(
            rawValue: ICDeviceTypeMask.scanner.rawValue | ICDeviceLocationTypeMask.local.rawValue | ICDeviceLocationTypeMask.bonjour.rawValue
        ) ?? .scanner
    }

    func start() {
        browser.start()
        onUpdate(devicesByName.keys.sorted())
    }

    func requestScan(deviceName: String) {
        guard let scanner = devicesByName[deviceName] else {
            onStatus("Scanner \(deviceName) is no longer available")
            return
        }
        scanner.delegate = self
        pendingScanDeviceName = deviceName
        if scanner.hasOpenSession {
            triggerScan(on: scanner)
        } else {
            onStatus("Opening ImageCaptureCore session on \(deviceName)…")
            scanner.requestOpenSession()
        }
    }

    private func triggerScan(on scanner: ICScannerDevice) {
        scanner.transferMode = .fileBased
        scanner.downloadsDirectory = FileManager.default.temporaryDirectory
        scanner.documentName = "fe-reader-scan-\(Int(Date().timeIntervalSince1970))"
        scanner.documentUTI = UTType.pdf.identifier
        onStatus("Scanning from \(scanner.name ?? "scanner")…")
        scanner.requestScan()
    }

    func deviceBrowser(_ browser: ICDeviceBrowser, didAdd device: ICDevice, moreComing: Bool) {
        if let scanner = device as? ICScannerDevice {
            let label = scanner.name ?? "Unnamed Scanner"
            devicesByName[label] = scanner
        }
        if !moreComing {
            onUpdate(devicesByName.keys.sorted())
        }
    }

    func deviceBrowser(_ browser: ICDeviceBrowser, didRemove device: ICDevice, moreGoing: Bool) {
        let label = device.name ?? "Unnamed Scanner"
        devicesByName.removeValue(forKey: label)
        if !moreGoing {
            onUpdate(devicesByName.keys.sorted())
        }
    }

    func didRemove(_ device: ICDevice) {
        let label = device.name ?? "Unnamed Scanner"
        devicesByName.removeValue(forKey: label)
        onUpdate(devicesByName.keys.sorted())
    }

    func device(_ device: ICDevice, didOpenSessionWithError error: (any Error)?) {
        if let error {
            onStatus("Scanner session error: \(error.localizedDescription)")
            pendingScanDeviceName = nil
            return
        }
        if let scanner = device as? ICScannerDevice,
           (scanner.name ?? "Unnamed Scanner") == pendingScanDeviceName {
            pendingScanDeviceName = nil
            triggerScan(on: scanner)
        }
    }

    func device(_ device: ICDevice, didCloseSessionWithError error: (any Error)?) {
        if let error {
            onStatus("Scanner closed with error: \(error.localizedDescription)")
        }
    }

    func scannerDevice(_ scanner: ICScannerDevice, didScanTo url: URL) {
        onStatus("Imported scan: \(url.lastPathComponent)")
        onScanFile(url)
    }

    func scannerDevice(_ scanner: ICScannerDevice, didCompleteScanWithError error: (any Error)?) {
        if let error {
            onStatus("Scan failed: \(error.localizedDescription)")
        }
    }
}

#if canImport(VisionKit)
@available(macOS 13.0, *)
struct LiveTextOverlayRepresentable: NSViewRepresentable {
    let image: NSImage

    func makeNSView(context: Context) -> NSImageView {
        let imageView = NSImageView(image: image)
        imageView.imageScaling = .scaleProportionallyUpOrDown
        let overlay = ImageAnalysisOverlayView()
        overlay.autoresizingMask = [.width, .height]
        overlay.frame = imageView.bounds
        overlay.preferredInteractionTypes = [.textSelection, .dataDetectors]
        imageView.addSubview(overlay)
        Task {
            let analyzer = ImageAnalyzer()
            let config = ImageAnalyzer.Configuration([.text, .machineReadableCode])
            if let analysis = try? await analyzer.analyze(image, orientation: .up, configuration: config) {
                await MainActor.run {
                    overlay.analysis = analysis
                }
            }
        }
        return imageView
    }

    func updateNSView(_ nsView: NSImageView, context: Context) {}
}
#endif

struct LiveTextPreviewSheet: View {
    @ObservedObject var appState: AppState

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text("VisionKit Live Text & Data Detectors")
                    .font(.headline)
                Spacer()
                Button("Close") { appState.showLiveTextSheet = false }
            }
            if let image = appState.liveTextPageImage {
                #if canImport(VisionKit)
                if #available(macOS 13.0, *) {
                    LiveTextOverlayRepresentable(image: image)
                        .frame(minWidth: 620, minHeight: 540)
                } else {
                    Image(nsImage: image)
                        .resizable()
                        .scaledToFit()
                        .frame(minWidth: 620, minHeight: 540)
                }
                #else
                Image(nsImage: image)
                    .resizable()
                    .scaledToFit()
                    .frame(minWidth: 620, minHeight: 540)
                #endif
            }
        }
        .padding()
    }
}

#if canImport(TipKit)
@available(macOS 14.0, *)
struct MarkdownAndDeskewTip: Tip {
    var title: Text { Text("Preview Markdown & Deskew Scans") }
    var message: Text? { Text("Drop .md files to preview & export PDFs, or use Deskew Scan to auto-crop photographed pages.") }
    var image: Image? { Image(systemName: "doc.viewfinder") }
}
#endif

struct MarkdownWebView: NSViewRepresentable {
    let html: String
    let baseURL: URL?

    func makeNSView(context: Context) -> WKWebView {
        let webView = WKWebView()
        webView.loadHTMLString(html, baseURL: baseURL)
        return webView
    }

    func updateNSView(_ webView: WKWebView, context: Context) {
        webView.loadHTMLString(html, baseURL: baseURL)
    }
}

struct MarkdownPreviewSheet: View {
    @ObservedObject var appState: AppState

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Text(appState.markdownPreviewURL?.lastPathComponent ?? "Markdown Preview")
                    .font(.headline)
                Spacer()
                if let url = appState.markdownPreviewURL {
                    Button("Quick Look") { appState.previewInQuickLook(url: url) }
                }
                Button("Export & Open as PDF…") { appState.exportMarkdownPreviewToPDF() }
                    .buttonStyle(.borderedProminent)
                Button("Close") { appState.showMarkdownPreview = false }
            }
            MarkdownWebView(
                html: appState.markdownPreviewHTML,
                baseURL: appState.markdownPreviewURL?.deletingLastPathComponent()
            )
            .frame(minWidth: 680, minHeight: 520)
        }
        .padding()
    }
}

#if canImport(PaperKit)
@available(macOS 26.0, *)
@MainActor
final class PaperMarkupSession: ObservableObject {
    weak var controller: PaperMarkupViewController?

    func snapshot() async -> (Data, CGRect)? {
        guard let markup = controller?.markup else { return nil }
        do {
            let data = try await markup.dataRepresentation()
            return (data, markup.bounds)
        } catch {
            return nil
        }
    }
}

@available(macOS 26.0, *)
struct PaperMarkupCanvas: NSViewControllerRepresentable {
    let page: PDFPage?
    let pageBounds: CGRect
    let session: PaperMarkupSession

    func makeNSViewController(context: Context) -> NSViewController {
        let host = NSViewController()
        let markup = PaperMarkup(bounds: CGRect(origin: .zero, size: pageBounds.size))
        let controller = PaperMarkupViewController(markup: markup, supportedFeatureSet: .latest)
        controller.isEditable = true
        if let page {
            let image = page.thumbnail(of: pageBounds.size, for: .mediaBox)
            let imageView = NSImageView(image: image)
            imageView.frame = CGRect(origin: .zero, size: pageBounds.size)
            imageView.imageScaling = .scaleAxesIndependently
            controller.contentView = imageView
        }
        session.controller = controller
        host.addChild(controller)
        controller.view.frame = host.view.bounds
        controller.view.autoresizingMask = [.width, .height]
        host.view.addSubview(controller.view)
        return host
    }

    func updateNSViewController(_ host: NSViewController, context: Context) {
        for child in host.children {
            child.view.frame = host.view.bounds
        }
    }
}

@available(macOS 26.0, *)
struct PaperMarkupEditorSheet: View {
    @ObservedObject var appState: AppState
    @Binding var isPresented: Bool
    @StateObject private var session = PaperMarkupSession()
    @State private var callout: String = "PaperKit callout"

    private var pageBounds: CGRect {
        appState.document.pdfDocument?
            .page(at: appState.document.currentPageIndex)?
            .bounds(for: .mediaBox) ?? CGRect(x: 0, y: 0, width: 612, height: 792)
    }

    var body: some View {
        VStack(spacing: 12) {
            HStack {
                Text("PaperKit Vector Markup (Page \(appState.document.currentPageIndex + 1))")
                    .font(.headline)
                Spacer()
                Button("Close") { isPresented = false }
            }
            TextField("Callout text committed with the annotation", text: $callout)
                .textFieldStyle(.roundedBorder)
            PaperMarkupCanvas(
                page: appState.document.pdfDocument?.page(at: appState.document.currentPageIndex),
                pageBounds: pageBounds,
                session: session
            )
            .frame(minWidth: 680, minHeight: 520)
            .border(Color.secondary.opacity(0.25))
            HStack {
                Text("Apply requires explicit review and emits a verified audit receipt.")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                Spacer()
                Button("Commit via Patch Plan…") {
                    Task { @MainActor in
                        let trimmed = callout.trimmingCharacters(in: .whitespacesAndNewlines)
                        guard !trimmed.isEmpty else {
                            appState.statusText = "PaperKit callout text is required"
                            return
                        }
                        guard let (data, bounds) = await session.snapshot() else {
                            appState.statusText = "PaperKit markup is empty or unavailable"
                            return
                        }
                        isPresented = false
                        appState.commitPaperMarkup(markupData: data, bounds: bounds, callout: trimmed)
                    }
                }
                .buttonStyle(.borderedProminent)
                .accessibilityIdentifier("fe.reader.paperkit.commit")
            }
        }
        .padding()
    }
}
#endif

struct PencilKitMarkupSheet: View {
    @EnvironmentObject private var appState: AppState
    @Binding var isPresented: Bool

    var body: some View {
        VStack(spacing: 12) {
            HStack {
                Text("Freehand Ink Markup (Page \(appState.document.currentPageIndex + 1))")
                    .font(.headline)
                Spacer()
                Button("Clear") { appState.inkStrokes = [] }
                Button("Commit Note…") {
                    let count = appState.inkStrokes.count
                    appState.annotationText = "Ink markup (\(count) stroke\(count == 1 ? "" : "s"))"
                    isPresented = false
                    appState.addNoteAnnotation()
                }
                .disabled(appState.inkStrokes.isEmpty)
                Button("Close") { isPresented = false }
            }
            .padding([.top, .horizontal])

            FreehandInkRepresentable(strokes: $appState.inkStrokes)
                .frame(minWidth: 560, minHeight: 380)
                .border(Color.secondary.opacity(0.25))
                .padding([.bottom, .horizontal])
        }
    }
}

struct FreehandInkRepresentable: NSViewRepresentable {
    @Binding var strokes: [[CGPoint]]

    func makeNSView(context: Context) -> FreehandInkNSView {
        let view = FreehandInkNSView()
        view.onStrokeAdded = { stroke in
            strokes.append(stroke)
        }
        return view
    }

    func updateNSView(_ nsView: FreehandInkNSView, context: Context) {
        if strokes.isEmpty && !nsView.strokes.isEmpty {
            nsView.strokes = []
            nsView.needsDisplay = true
        }
    }
}

final class FreehandInkNSView: NSView {
    var strokes: [[CGPoint]] = []
    private var currentStroke: [CGPoint] = []
    var onStrokeAdded: (([CGPoint]) -> Void)?

    override var isFlipped: Bool { true }

    override func mouseDown(with event: NSEvent) {
        let pt = convert(event.locationInWindow, from: nil)
        currentStroke = [pt]
        needsDisplay = true
    }

    override func mouseDragged(with event: NSEvent) {
        let pt = convert(event.locationInWindow, from: nil)
        currentStroke.append(pt)
        needsDisplay = true
    }

    override func mouseUp(with event: NSEvent) {
        if !currentStroke.isEmpty {
            strokes.append(currentStroke)
            onStrokeAdded?(currentStroke)
            currentStroke = []
            needsDisplay = true
        }
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor.textBackgroundColor.setFill()
        dirtyRect.fill()
        NSColor.systemBlue.setStroke()
        for stroke in strokes + (currentStroke.isEmpty ? [] : [currentStroke]) {
            guard stroke.count >= 2 else { continue }
            let path = NSBezierPath()
            path.lineWidth = 2.5
            path.lineCapStyle = .round
            path.move(to: stroke[0])
            for pt in stroke.dropFirst() {
                path.line(to: pt)
            }
            path.stroke()
        }
    }
}

@MainActor
final class QuickLookCoordinator: NSObject, @MainActor QLPreviewPanelDataSource {
    static let shared = QuickLookCoordinator()
    private var currentURL: URL?

    func preview(url: URL) {
        currentURL = url
        guard let panel = QLPreviewPanel.shared() else { return }
        panel.dataSource = self
        panel.reloadData()
        panel.makeKeyAndOrderFront(nil)
    }

    func numberOfPreviewItems(in panel: QLPreviewPanel!) -> Int {
        currentURL == nil ? 0 : 1
    }

    func previewPanel(_ panel: QLPreviewPanel!, previewItemAt index: Int) -> (any QLPreviewItem)! {
        currentURL as NSURL?
    }
}

struct InspectPdfIntent: AppIntent {
    static let title: LocalizedStringResource = "Inspect Local PDF"
    static let description = IntentDescription("Runs read-only Fe Reader inspection on a local PDF path.")

    @IntentParameter(title: "PDF File Path")
    var filePath: String

    func perform() async throws -> some IntentResult & ReturnsValue<String> {
        if let result = InProcessAbiBridge.runReadOnly(.inspect, path: filePath) {
            let output = result.status == 0 ? result.stdout : result.stderr
            return .result(value: output)
        }
        let result = NativeCliAdapter.run(arguments: ["inspect", filePath, "--json"])
        let output = result.exitCode == 0 ? result.stdout : result.stderr
        return .result(value: output)
    }
}

struct FeReaderShortcuts: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: InspectPdfIntent(),
            phrases: ["Inspect PDF in \(.applicationName)"],
            shortTitle: "Inspect PDF",
            systemImageName: "doc.text.magnifyingglass"
        )
    }
}

struct SignatureApplyEnvelope: Codable {
    let prepared: PreparedSignatureOutput?
}

struct PreparedSignatureOutput: Codable {
    let byte_range: [UInt64]
    let signed_data_hex: String
}

enum KeychainCmsSigner {
    static func availableIdentityNames() -> [String] {
        let query: [String: Any] = [
            kSecClass as String: kSecClassIdentity,
            kSecMatchLimit as String: kSecMatchLimitAll,
            kSecReturnRef as String: true,
        ]
        var result: AnyObject?
        guard SecItemCopyMatching(query as CFDictionary, &result) == errSecSuccess,
              let items = result as? [SecIdentity] else {
            return []
        }
        return items.compactMap { identity in
            var cert: SecCertificate?
            guard SecIdentityCopyCertificate(identity, &cert) == errSecSuccess, let cert else {
                return nil
            }
            return SecCertificateCopySubjectSummary(cert) as String?
        }
    }

    static func firstIdentity() -> (SecIdentity, String)? {
        let query: [String: Any] = [
            kSecClass as String: kSecClassIdentity,
            kSecMatchLimit as String: 1,
            kSecReturnRef as String: true,
        ]
        var result: AnyObject?
        guard SecItemCopyMatching(query as CFDictionary, &result) == errSecSuccess,
              let cf = result,
              CFGetTypeID(cf) == SecIdentityGetTypeID() else {
            return nil
        }
        let identity = unsafeBitCast(cf, to: SecIdentity.self)
        var cert: SecCertificate?
        let name: String
        if SecIdentityCopyCertificate(identity, &cert) == errSecSuccess, let cert {
            name = (SecCertificateCopySubjectSummary(cert) as String?) ?? "Keychain Signer"
        } else {
            name = "Keychain Signer"
        }
        return (identity, name)
    }

    static func signDetached(data: Data, identity: SecIdentity) throws -> Data {
        var encoder: CMSEncoder?
        let createStatus = CMSEncoderCreate(&encoder)
        guard createStatus == errSecSuccess, let encoder else {
            throw NSError(domain: NSOSStatusErrorDomain, code: Int(createStatus))
        }
        let addStatus = CMSEncoderAddSigners(encoder, identity)
        guard addStatus == errSecSuccess else {
            throw NSError(domain: NSOSStatusErrorDomain, code: Int(addStatus))
        }
        _ = CMSEncoderSetHasDetachedContent(encoder, true)
        _ = CMSEncoderAddSignedAttributes(encoder, .attrSigningTime)
        let updateStatus = data.withUnsafeBytes { buf -> OSStatus in
            guard let base = buf.baseAddress else { return errSecParam }
            return CMSEncoderUpdateContent(encoder, base, buf.count)
        }
        guard updateStatus == errSecSuccess else {
            throw NSError(domain: NSOSStatusErrorDomain, code: Int(updateStatus))
        }
        var encoded: CFData?
        let copyStatus = CMSEncoderCopyEncodedContent(encoder, &encoded)
        guard copyStatus == errSecSuccess, let out = encoded as Data? else {
            throw NSError(domain: NSOSStatusErrorDomain, code: Int(copyStatus))
        }
        return out
    }

    static func decodeHex(_ hex: String) -> Data? {
        let chars = Array(hex.utf8)
        guard chars.count % 2 == 0 else { return nil }
        var data = Data(capacity: chars.count / 2)
        var i = 0
        while i < chars.count {
            let pair = String(bytes: [chars[i], chars[i + 1]], encoding: .ascii) ?? ""
            guard let byte = UInt8(pair, radix: 16) else { return nil }
            data.append(byte)
            i += 2
        }
        return data
    }
}

#if canImport(FoundationModels)
@available(macOS 26.0, *)
@Generable
struct LocalPdfQaResponse {
    @Guide(description: "Concise answer grounded strictly in the provided PDF page text.")
    var answer: String
    @Guide(description: "Short verbatim quotes from the page supporting the answer.")
    var citations: [String]
}
#endif

// MARK: - PDFKit Views

struct PDFReaderRepresentable: NSViewRepresentable {
    let pdfDocument: PDFDocument
    @ObservedObject var appState: AppState

    func makeCoordinator() -> Coordinator {
        Coordinator(appState: appState)
    }

    func makeNSView(context: Context) -> PDFView {
        let view = PDFView()
        view.autoScales = true
        view.displayMode = .singlePageContinuous
        view.displaysPageBreaks = true
        view.backgroundColor = NSColor.textBackgroundColor
        view.document = pdfDocument
        NotificationCenter.default.addObserver(
            context.coordinator,
            selector: #selector(Coordinator.pageChanged(_:)),
            name: Notification.Name.PDFViewPageChanged,
            object: view
        )
        DispatchQueue.main.async {
            appState.pdfViewRef = view
            appState.document.zoomFactor = view.scaleFactor
        }
        return view
    }

    func updateNSView(_ view: PDFView, context: Context) {
        if view.document !== pdfDocument {
            view.document = pdfDocument
            view.autoScales = true
        }
    }

    final class Coordinator: NSObject {
        let appState: AppState

        init(appState: AppState) {
            self.appState = appState
        }

        @objc func pageChanged(_ notification: Notification) {
            guard let view = notification.object as? PDFView,
                  let page = view.currentPage,
                  let doc = view.document else { return }
            let idx = doc.index(for: page)
            Task { @MainActor in
                appState.document.currentPageIndex = idx
                appState.document.zoomFactor = view.scaleFactor
            }
        }
    }
}

struct PDFThumbnailRepresentable: NSViewRepresentable {
    let pdfView: PDFView

    func makeNSView(context: Context) -> PDFThumbnailView {
        let thumb = PDFThumbnailView()
        thumb.pdfView = pdfView
        thumb.thumbnailSize = NSSize(width: 96, height: 128)
        thumb.backgroundColor = .clear
        return thumb
    }

    func updateNSView(_ nsView: PDFThumbnailView, context: Context) {
        if nsView.pdfView !== pdfView {
            nsView.pdfView = pdfView
        }
    }
}

// MARK: - Preview Verification Capture

private func scheduleCaptureIfRequested() {
    guard verificationOptions.enabled else { return }
    let delay: DispatchTimeInterval = verificationOptions.fixturePath == nil ? .milliseconds(1000) : .milliseconds(2000)
    DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
        NSApp.activate(ignoringOtherApps: true)
        if let win = NSApplication.shared.windows.first {
            win.makeKeyAndOrderFront(nil)
            win.displayIfNeeded()
        }
        captureScreenshot()
    }
}

private func captureScreenshot() {
    guard let window = NSApplication.shared.windows.first else { return }
    let url = URL(fileURLWithPath: verificationOptions.outputPath)
    try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)

    let sc = Process()
    sc.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    sc.arguments = ["-x", "-o", "-l", "\(window.windowNumber)", url.path]
    if (try? sc.run()) != nil {
        sc.waitUntilExit()
        if sc.terminationStatus == 0, FileManager.default.fileExists(atPath: url.path) {
            try? FileManager.default.removeItem(atPath: "/tmp/fe-reader-capture-preview")
            return
        }
    }

    guard let contentView = window.contentView else { return }
    let bounds = contentView.bounds
    guard bounds.width > 0, bounds.height > 0,
          let rep = contentView.bitmapImageRepForCachingDisplay(in: bounds) else { return }
    contentView.cacheDisplay(in: bounds, to: rep)
    guard let data = rep.representation(using: .png, properties: [:]) else { return }
    try? data.write(to: url, options: .atomic)
    try? FileManager.default.removeItem(atPath: "/tmp/fe-reader-capture-preview")
}

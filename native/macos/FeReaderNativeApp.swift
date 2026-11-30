import AppKit
import CryptoKit
import Foundation
import PDFKit
import SwiftUI
import UniformTypeIdentifiers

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
                    appState.openVerificationFixtureIfNeeded()
                    scheduleCaptureIfRequested()
                }
        }
        .commands {
            CommandGroup(after: .newItem) {
                Divider()
                Button("Open PDF…") { appState.openDocumentPicker() }
                    .keyboardShortcut("o", modifiers: .command)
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
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.setActivationPolicy(.regular)
        NSApp.activate(ignoringOtherApps: true)
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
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
    @Published var cliAvailable: Bool = NativeCliAdapter.executableURL() != nil
    @Published var isDropTargeted: Bool = false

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
        selectedSidebar = .reader
        statusText = "\(url.lastPathComponent) • \(pdf.pageCount) page\(pdf.pageCount == 1 ? "" : "s")"

        recents.removeAll { $0.url == url }
        recents.insert(RecentDocItem(url: url), at: 0)
        if recents.count > 10 {
            recents.removeLast(recents.count - 10)
        }

        inspectDocument()
    }

    func handleDrop(providers: [NSItemProvider]) -> Bool {
        guard let provider = providers.first(where: { $0.canLoadObject(ofClass: URL.self) }) else {
            return false
        }
        _ = provider.loadObject(ofClass: URL.self) { [weak self] url, _ in
            guard let url else { return }
            Task { @MainActor [weak self] in
                self?.openDocument(at: url)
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
        runCli(title: "Inspect", args: { path in ["inspect", path, "--json"] })
    }

    func inspectMetadata() {
        runCli(title: "Metadata", args: { path in ["metadata", path, "--json"] })
    }

    func validateDocument() {
        runCli(title: "Lab Validate", args: { path in ["lab", "inspect", path, "--json"] })
    }

    func auditAccessibility() {
        runCli(title: "Accessibility", args: { path in ["accessibility", path, "--json"] })
    }

    func planMetadataScrub() {
        runCli(title: "Metadata Scrub (Plan-Only)", args: { path in
            ["metadata-scrub", path, "--profile", "clean-share", "--plan-only", "--json"]
        })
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
                        Button {
                            appState.jump(to: sel)
                        } label: {
                            Text("Match \(idx + 1): \(sel.string ?? "")")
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

                Button("Plan Metadata Scrub (No Write)") {
                    appState.planMetadataScrub()
                }
                .disabled(appState.document.phase != .open)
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

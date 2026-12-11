import SwiftUI
import WebKit

struct DocumentEditorScreen: View {
    @ObservedObject var session: PhoneSession
    let space: SpacesReadModelSpaceDto
    let project: SpacesReadModelProjectDto
    let document: ProjectDocumentSummaryDto
    let isNew: Bool

    var body: some View {
        DocumentEditorView(session: session, boot: [
            "spaceId": space.spaceId, "sourceProjectId": project.sourceProjectId, "documentId": document.documentId,
            "heading": "\(project.name) document", "projectName": project.name, "parentSpaceName": space.name,
            "newDocument": isNew,
        ], authority: DocumentAuthority(acceptedEpoch: document.acceptedEpoch, grantEpoch: document.grantEpoch,
                                         closed: !space.isActive, readOnly: !space.editable))
        .ignoresSafeArea(edges: .bottom)
        .navigationTitle(project.name)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if space.isActive {
                Menu("Export", systemImage: "square.and.arrow.up") {
                    Button("Markdown") { session.documentEditor.export("markdown") }
                    Button("PDF") { session.documentEditor.export("pdf") }
                    Button("Word document") { session.documentEditor.export("word") }
                }
            }
            if space.editable {
                Button("Formatting", systemImage: "textformat") { session.documentEditor.format("palette") }
            }
        }
    }
}

struct DocumentAuthority: Equatable {
    let acceptedEpoch: UInt64
    let grantEpoch: UInt64
    let closed: Bool
    let readOnly: Bool

    var fields: [String: Any] {
        ["acceptedEpoch": acceptedEpoch, "grantEpoch": grantEpoch, "closed": closed, "readOnly": readOnly]
    }
}

struct DocumentEditorView: UIViewRepresentable {
    @ObservedObject var session: PhoneSession
    let boot: [String: Any]
    let authority: DocumentAuthority

    func makeCoordinator() -> DocumentEditorHost { session.documentEditor }

    func makeUIView(context: Context) -> WKWebView {
        context.coordinator.show(boot: boot, authority: authority)
    }

    func updateUIView(_ view: WKWebView, context: Context) {
        context.coordinator.follow(authority)
    }

    static func dismantleUIView(_ view: WKWebView, coordinator: DocumentEditorHost) {
        coordinator.empty()
    }
}

@MainActor
final class DocumentEditorHost: NSObject, WKScriptMessageHandlerWithReply, WKURLSchemeHandler, WKNavigationDelegate {
    private unowned let session: PhoneSession
    private(set) var webView: WKWebView?
    private var stopped: Set<ObjectIdentifier> = []
    private var boot: [String: Any]?
    private var authority: DocumentAuthority?

    init(session: PhoneSession) { self.session = session }

    var holdsDocument: Bool { boot != nil }

    func start() {
        if webView == nil { load() }
    }

    @discardableResult
    private func load() -> WKWebView {
        let configuration = WKWebViewConfiguration()
        configuration.setURLSchemeHandler(self, forURLScheme: "facets-editor")
        configuration.setURLSchemeHandler(self, forURLScheme: "facets-file")
        configuration.userContentController.addScriptMessageHandler(self, contentWorld: .page, name: "facets")
        let view = DocumentWebView(frame: PhoneApp.keyWindow?.bounds ?? .zero, configuration: configuration)
        view.format = { [unowned self] in format($0) }
        view.isInspectable = false
        view.navigationDelegate = self
        view.load(URLRequest(url: URL(string: "facets-editor://app/index.html")!))
        webView = view
        return view
    }

    func show(boot: [String: Any], authority: DocumentAuthority) -> WKWebView {
        self.boot = boot
        self.authority = authority
        let view = webView ?? load()
        offerFormatting()
        call("window.__facetsDocument && window.__facetsDocument(document)", ["document": document ?? NSNull()])
        return view
    }

    func empty() {
        boot = nil
        authority = nil
        offerFormatting()
        call("window.__facetsDocument && window.__facetsDocument(null)", [:])
    }

    private var document: [String: Any]? {
        guard let boot, let authority else { return nil }
        return boot.merging(authority.fields) { $1 }
    }

    func runtimeUpdated(_ json: String) {
        emit("facets://app-runtime-updated", json)
    }

    func follow(_ next: DocumentAuthority) {
        guard next != authority else { return }
        authority = next
        offerFormatting()
        call("window.__facetsDocumentAuthority && window.__facetsDocumentAuthority(authority)", ["authority": next.fields])
    }

    func format(_ command: String) {
        call("window.__facetsFormatting && window.__facetsFormatting(command)", ["command": command])
    }

    func export(_ format: String) {
        call("window.__facetsExport && window.__facetsExport(format)", ["format": format])
    }

    func renderPDF() -> Data? {
        guard let webView, holdsDocument else { return nil }
        let pages = DocumentPDFPages(paper: Locale.current.measurementSystem == .us
            ? CGRect(x: 0, y: 0, width: 612, height: 792)
            : CGRect(x: 0, y: 0, width: 595.28, height: 841.89))
        pages.addPrintFormatter(webView.viewPrintFormatter(), startingAtPageAt: 0)
        let pdf = NSMutableData()
        UIGraphicsBeginPDFContextToData(pdf, pages.paperRect, nil)
        pages.prepare(forDrawingPages: NSRange(location: 0, length: pages.numberOfPages))
        for page in 0..<pages.numberOfPages {
            UIGraphicsBeginPDFPage()
            pages.drawPage(at: page, in: UIGraphicsGetPDFContextBounds())
        }
        UIGraphicsEndPDFContext()
        return pages.numberOfPages > 0 ? pdf as Data : nil
    }

    private static let formatting = [("Heading 1", "heading1"), ("Heading 2", "heading2"), ("Heading 3", "heading3"),
                                     ("Plain text", "paragraph"), ("Bulleted list", "bulletList"), ("Numbered list", "orderedList"),
                                     ("Quote", "blockquote"), ("Code", "inlineCode"), ("Code block", "codeBlock"), ("Link", "link"),
                                     ("Add comment", "comment")]

    private func offerFormatting() {
        let editable = authority.map { !$0.closed && !$0.readOnly } ?? false
        webView?.accessibilityCustomActions = editable ? Self.formatting.map { name, command in
            let action = UIAccessibilityCustomAction(name: name) { [weak self] _ in self?.format(command); return true }
            action.category = UIAccessibilityCustomAction.editCategory
            return action
        } : nil
    }

    private func emit(_ event: String, _ payloadJson: String) {
        call("window.__facetsNative && window.__facetsNative.emit(event, payload)", ["event": event, "payload": payloadJson])
    }

    private func call(_ script: String, _ arguments: [String: Any]) {
        webView?.callAsyncJavaScript(script, arguments: arguments, in: nil, in: .page)
    }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) async -> (Any?, String?) {
        guard message.frameInfo.isMainFrame, message.frameInfo.securityOrigin.protocol == "facets-editor",
              let body = message.body as? [String: Any], let command = body["command"] as? String else {
            return (nil, "The document editor is unavailable.")
        }
        switch command {
        case "facets_editor_document":
            let json = document.flatMap { try? JSONSerialization.data(withJSONObject: $0) }
            return (json.flatMap { String(data: $0, encoding: .utf8) } ?? "null", nil)
        default:
            let sent = await session.documentEditorSend(command, body["request"] as? String ?? "null")
            return (sent.value, sent.words)
        }
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        webView.reload()
    }

    func webView(_ webView: WKWebView, start task: any WKURLSchemeTask) {
        guard let url = task.request.url else { return }
        Task {
            if url.scheme == "facets-editor" {
                let file = Bundle.main.url(forResource: "editor", withExtension: nil)?.appendingPathComponent(url.path)
                let data = await Task.detached(priority: .utility) { file.flatMap { try? Data(contentsOf: $0) } }.value
                guard let file, let data else { return fail(task) }
                respond(task, url: url, type: FileHandoff.mimeType(ofExtension: file.pathExtension), data: data)
            } else {
                let parts = url.path.split(separator: "/").map(String.init)
                guard let spaceId = url.host, parts.count == 2,
                      let embed = await session.fileEmbed(spaceId: spaceId, fileId: parts[0], original: parts[1] == "original") else {
                    return fail(task)
                }
                respond(task, url: url, type: embed.contentType, data: embed.bytes)
            }
        }
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction) async -> WKNavigationActionPolicy {
        guard let url = action.request.url else { return .cancel }
        if url.scheme == "facets-editor", action.targetFrame?.isMainFrame == true { return .allow }
        if ["https", "mailto"].contains(url.scheme) { await PhoneApp.open(url) }
        return .cancel
    }

    func webView(_ webView: WKWebView, stop task: any WKURLSchemeTask) {
        stopped.insert(ObjectIdentifier(task))
    }

    private func respond(_ task: any WKURLSchemeTask, url: URL, type: String, data: Data) {
        guard stopped.remove(ObjectIdentifier(task)) == nil else { return }
        let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: [
            "Content-Type": type, "X-Content-Type-Options": "nosniff", "Cache-Control": "no-store",
        ])!
        task.didReceive(response)
        task.didReceive(data)
        task.didFinish()
    }

    private func fail(_ task: any WKURLSchemeTask) {
        guard stopped.remove(ObjectIdentifier(task)) == nil else { return }
        task.didReceive(HTTPURLResponse(url: task.request.url!, statusCode: 404, httpVersion: nil, headerFields: nil)!)
        task.didFinish()
    }
}

private final class DocumentPDFPages: UIPrintPageRenderer {
    private let paper: CGRect

    init(paper: CGRect) {
        self.paper = paper
        super.init()
    }

    override var paperRect: CGRect { paper }
    override var printableRect: CGRect { paper.insetBy(dx: 54, dy: 54) }
}

final class DocumentWebView: WKWebView {
    var format: (String) -> Void = { _ in }

    override func toggleBoldface(_ sender: Any?) { format("bold") }
    override func toggleItalics(_ sender: Any?) { format("italic") }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        action != #selector(toggleUnderline(_:)) && super.canPerformAction(action, withSender: sender)
    }
}

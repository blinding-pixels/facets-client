import PhotosUI
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

@MainActor
final class FileHandoff: ObservableObject {
    static let shared = FileHandoff()

    struct Request: Identifiable {
        let id = UUID()
        let types: [UTType]
        let suggestedName: String?
        let answer: (URL?) -> Void
    }

    @Published var request: Request?
    @Published var preview: URL?
    var folderChooser: ((String) -> URL?)?
    private var reachable: URL?

    nonisolated static func mimeType(ofExtension pathExtension: String) -> String {
        UTType(filenameExtension: pathExtension)?.preferredMIMEType ?? "application/octet-stream"
    }

    nonisolated static func pickFile(_ kind: PickedFileKind) -> String? {
        ask(types: types(kind), suggestedName: nil)?.path
    }

    nonisolated static func chooseSaveDestination(suggestedName: String) -> String? {
        ask(types: [.folder], suggestedName: suggestedName).map { unusedName(suggestedName, in: $0).path }
    }

    private nonisolated static func unusedName(_ name: String, in folder: URL) -> URL {
        let base = (name as NSString).deletingPathExtension
        let pathExtension = (name as NSString).pathExtension
        var candidate = folder.appendingPathComponent(name)
        var number = 2
        while FileManager.default.fileExists(atPath: candidate.path) {
            let numbered = "\(base) \(number)"
            candidate = folder.appendingPathComponent(pathExtension.isEmpty ? numbered : "\(numbered).\(pathExtension)")
            number += 1
        }
        return candidate
    }

    nonisolated static func open(_ url: URL) {
        DispatchQueue.main.async { shared.preview = url }
    }

    private nonisolated static func ask(types: [UTType], suggestedName: String?) -> URL? {
        let answered = DispatchSemaphore(value: 0)
        var chosen: URL?
        DispatchQueue.main.async {
            if types == [.folder], let name = suggestedName, let chooser = shared.folderChooser {
                chosen = chooser(name)
                answered.signal()
                return
            }
            shared.request = Request(types: types, suggestedName: suggestedName) { url in
                chosen = url
                answered.signal()
            }
        }
        answered.wait()
        return chosen
    }

    private nonisolated static func types(_ kind: PickedFileKind) -> [UTType] {
        switch kind {
        case .any: [.item]
        case .markdown: [UTType(filenameExtension: "md") ?? .plainText, .plainText]
        case .pdf: [.pdf]
        case .word: [UTType(filenameExtension: "docx") ?? .data]
        case .image: [.image]
        case .backup: [.data]
        }
    }

    nonisolated static func savedJPEG(_ image: UIImage) -> URL? {
        let scale = min(1, 2048 / max(image.size.width, image.size.height))
        let size = CGSize(width: image.size.width * scale, height: image.size.height * scale)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let data = UIGraphicsImageRenderer(size: size, format: format).jpegData(withCompressionQuality: 0.85) { _ in
            image.draw(in: CGRect(origin: .zero, size: size))
        }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("picture-\(UUID().uuidString).jpg")
        return (try? data.write(to: url)) == nil ? nil : url
    }

    func answer(_ url: URL?) {
        let request = request
        self.request = nil
        if let url, url.startAccessingSecurityScopedResource() {
            reachable?.stopAccessingSecurityScopedResource()
            reachable = url
        }
        request?.answer(url)
    }
}

@MainActor
final class PromptHost: ObservableObject {
    private struct Held { weak var host: PromptHost? }
    private final class Open { var hosts: [Held] = [] }
    private static let open = Open()

    init() { Self.open.hosts.append(Held(host: self)) }

    var isTopmost: Bool {
        Self.open.hosts.removeAll { $0.host == nil }
        return Self.open.hosts.last?.host === self
    }
}

extension View {
    func platformPrompts(_ session: PhoneSession) -> some View { modifier(PlatformPrompts(session: session)) }
}

struct PlatformPrompts: ViewModifier {
    @ObservedObject var session: PhoneSession
    @ObservedObject private var handoff = FileHandoff.shared
    @ObservedObject private var words = WordComparison.shared
    @StateObject private var promptHost = PromptHost()
    @State private var photo: PhotosPickerItem?

    private func here<Value>(_ value: Value?) -> Value? { promptHost.isTopmost ? value : nil }

    func body(content: Content) -> some View {
        content
            .fileImporter(isPresented: Binding(get: { here(handoff.request).map { $0.types != [.image] } ?? false }, set: { _ in }),
                          allowedContentTypes: handoff.request?.types ?? [.item], allowsMultipleSelection: false) { result in
                handoff.answer((try? result.get())?.first)
            } onCancellation: {
                handoff.answer(nil)
            }
            .photosPicker(isPresented: Binding(get: { here(handoff.request)?.types == [.image] && photo == nil },
                                               set: { if !$0, photo == nil { handoff.answer(nil) } }),
                          selection: $photo, matching: .images)
            .onChange(of: photo) { _, item in
                guard let item else { return }
                Task {
                    let data = try? await item.loadTransferable(type: Data.self)
                    photo = nil
                    handoff.answer(data.flatMap(UIImage.init(data:)).flatMap(FileHandoff.savedJPEG))
                }
            }
            .sheet(item: Binding(get: { here(session.phraseEntry) }, set: { _ in })) { prompt in
                RecoveryPhraseEntryView(prompt: prompt) { session.answerPhraseEntry($0) }
            }
            .quickLookPreview(Binding(get: { here(handoff.preview) }, set: { handoff.preview = $0 }))
            .sheet(item: Binding(get: { here(words.prompt) }, set: { words.prompt = $0 })) { prompt in
                WordComparisonView(prompt: prompt) { words.answer($0) }
            }
            .onChange(of: session.phase) { _, phase in
                guard phase != .ready else { return }
                words.answer(false)
                handoff.preview = nil
            }
    }
}

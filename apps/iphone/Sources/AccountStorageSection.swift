import SwiftUI

struct AccountStorageSection: View {
    @ObservedObject var session: PhoneSession
    @State private var opening = false
    @State private var message: String?

    private var storage: AccountStorageDto? { session.held(.accountStorage) }

    var body: some View {
        Section("Storage") {
            if let storage, storage.available {
                VStack(alignment: .leading, spacing: Tokens.Spacing.tight) {
                    ProgressView(value: Self.percent(storage), total: 100)
                    RowStack(spacing: Tokens.Spacing.regular) {
                        Text("\(StorageSection.bytes(storage.usedBytes)) of \(StorageSection.bytes(storage.limitBytes))")
                        Spacer()
                        Text(Self.percentWords(storage))
                    }
                    .font(Tokens.Typeface.status)
                    .foregroundStyle(Tokens.Tint.secondary)
                }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel("Storage used")
                .accessibilityValue("\(StorageSection.bytes(storage.usedBytes)) of \(StorageSection.bytes(storage.limitBytes)), \(Self.percentWords(storage))")
            } else {
                Text("Your storage shows here once Facets reaches the internet.")
            }
            Button(opening ? "Opening billing…" : "Get more storage") { getMore() }
                .disabled(opening)
            if let message {
                Text(message).accessibilityAddTraits(.updatesFrequently)
            }
        }
    }

    private func getMore() {
        opening = true
        Task {
            message = await openAccountBilling(session, .personalStorage,
                                               opened: "Finish the purchase in your browser. Files waiting for room upload by themselves once it's done.")
            opening = false
        }
    }

    static func percent(_ storage: AccountStorageDto) -> Double {
        storage.limitBytes == 0 ? 0 : min(100, Double(storage.usedBytes) / Double(storage.limitBytes) * 100)
    }

    static func percentWords(_ storage: AccountStorageDto) -> String {
        let percent = percent(storage)
        return percent > 0 && percent < 1 ? "Less than 1%" : "\(Int(percent.rounded()))%"
    }
}

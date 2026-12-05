import Foundation

struct TodayItem: Identifiable, Equatable {
    typealias Kind = SpaceOperationalDayItemKindDto

    let id: String
    let recordId: String
    let spaceId: String
    let projectId: String?
    let occurrence: String?
    let kind: Kind
    let title: String
    let spaceName: String
    let at: String?
    let endsAt: String?
    let overdue: Bool
    let backlog: Bool

    init(_ item: SpaceOperationalDayItemDto, spaceName: String) {
        id = item.id
        recordId = item.recordId
        spaceId = item.spaceId
        projectId = item.sourceProjectId
        occurrence = item.occurrence
        kind = item.kind
        title = item.title
        self.spaceName = spaceName
        at = item.at
        endsAt = item.endsAt
        overdue = item.overdue
        backlog = item.backlog
    }

    func timeLabel(_ times: Times) -> String {
        overdue ? "Overdue" : backlog ? "Anytime today" : times.span(at, endsAt) ?? "All day"
    }
}

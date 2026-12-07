import FeReaderShared
import SwiftUI
import WidgetKit

public struct FeReaderRecentEntry: TimelineEntry {
    public let date: Date
    public let recents: [SharedRecentRecord]

    public init(date: Date, recents: [SharedRecentRecord]) {
        self.date = date
        self.recents = recents
    }
}

public struct FeReaderRecentTimelineProvider: TimelineProvider {
    public init() {}

    public func placeholder(in context: Context) -> FeReaderRecentEntry {
        FeReaderRecentEntry(
            date: .now,
            recents: [SharedRecentRecord(path: "/tmp/sample.pdf", fileName: "Sample.pdf", pageCount: 1)]
        )
    }

    public func getSnapshot(in context: Context, completion: @escaping (FeReaderRecentEntry) -> Void) {
        completion(FeReaderRecentEntry(date: .now, recents: LocalRecentsStore.load()))
    }

    public func getTimeline(in context: Context, completion: @escaping (Timeline<FeReaderRecentEntry>) -> Void) {
        let entry = FeReaderRecentEntry(date: .now, recents: LocalRecentsStore.load())
        let next = Calendar.current.date(byAdding: .minute, value: 30, to: .now) ?? .now
        completion(Timeline(entries: [entry], policy: .after(next)))
    }
}

public struct FeReaderWidgetEntryView: View {
    public let entry: FeReaderRecentEntry

    public init(entry: FeReaderRecentEntry) {
        self.entry = entry
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Fe Reader")
                .font(.headline)
            if entry.recents.isEmpty {
                Text("No recent PDFs")
                    .font(.caption)
                    .foregroundStyle(.secondary)
            } else {
                ForEach(entry.recents.prefix(4)) { item in
                    HStack {
                        Image(systemName: "doc.text")
                        Text(item.fileName)
                            .lineLimit(1)
                        Spacer()
                        Text("\(item.pageCount)p")
                            .foregroundStyle(.secondary)
                    }
                    .font(.caption)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(12)
        .containerBackground(.fill.tertiary, for: .widget)
    }
}

#if DEBUG
import Foundation

enum MockGraphSeed {
    static func make() -> (pages: [PageDocument], recents: [String]) {
        let today = DateHelper.addingDays(0)
        let yesterday = DateHelper.addingDays(-1)
        let twoDaysAgo = DateHelper.addingDays(-2)
        let tomorrow = DateHelper.addingDays(1)

        let todayTitle = DateHelper.ordinalTitle(for: today)
        let yesterdayTitle = DateHelper.ordinalTitle(for: yesterday)
        let twoDaysAgoTitle = DateHelper.ordinalTitle(for: twoDaysAgo)
        let tomorrowTitle = DateHelper.ordinalTitle(for: tomorrow)

        let todayPage = PageDocument(
            id: DateHelper.pageID(for: today),
            title: todayTitle,
            dateISO: DateHelper.isoString(for: today),
            aliases: [],
            properties: [],
            blocks: [
                BlockNode(text: "Morning", depth: 0, kind: .heading, headingLevel: 2, createdAt: DateHelper.timeAt(8, 15, on: today)),
                BlockNode(text: "Coffee with [[Dana]] at Blue Bottle", depth: 1, kind: .bullet, createdAt: DateHelper.timeAt(8, 30, on: today)),
                BlockNode(text: "She thinks the [[Q1 Budget]] leaves more room for relay infrastructure", depth: 2, kind: .bullet, createdAt: DateHelper.timeAt(8, 34, on: today)),
                BlockNode(text: "Send estimate to [[Dana]]", depth: 2, kind: .todo, dueDate: yesterday, createdAt: DateHelper.timeAt(8, 36, on: today)),
                BlockNode(text: "Review proposal [[\(todayTitle)]]", depth: 1, kind: .todo, dueDate: DateHelper.addingDays(3, to: today), createdAt: DateHelper.timeAt(9, 10, on: today)),

                BlockNode(text: "Utopia iOS Redesign", depth: 0, kind: .heading, headingLevel: 2, createdAt: DateHelper.timeAt(10, 5, on: today)),
                BlockNode(text: "Ship prototype using pure SwiftUI & mock data first #mobile #design", depth: 1, kind: .bullet, createdAt: DateHelper.timeAt(10, 8, on: today)),
                BlockNode(text: "Direct inline block editing with keyboard accessory bar", depth: 2, kind: .todo, isChecked: true, createdAt: DateHelper.timeAt(10, 12, on: today)),
                BlockNode(text: "Swipe right to indent, left to outdent or focus", depth: 2, kind: .bullet, createdAt: DateHelper.timeAt(10, 14, on: today)),
                BlockNode(text: "Tap any [[page]] or #tag without raw brackets", depth: 2, kind: .bullet, createdAt: DateHelper.timeAt(10, 16, on: today)),
                BlockNode(text: "Make the editor feel effortless with one thumb — zero Tab key, zero brackets.", depth: 1, kind: .quote, createdAt: DateHelper.timeAt(10, 22, on: today)),

                BlockNode(text: "Relay Sync Notes", depth: 0, kind: .bullet, createdAt: DateHelper.timeAt(11, 40, on: today)),
                BlockNode(text: "Verify offline queue merges cleanly on reconnect with [[Relay Spec]]", depth: 1, kind: .todo, isChecked: false, createdAt: DateHelper.timeAt(11, 42, on: today)),
                BlockNode(text: "utopia sync inspect --deep", depth: 1, kind: .code, createdAt: DateHelper.timeAt(11, 45, on: today)),

                BlockNode(text: "Evening", depth: 0, kind: .heading, headingLevel: 2, createdAt: DateHelper.timeAt(13, 0, on: today)),
                BlockNode(text: "Pick up groceries on the way home", depth: 1, kind: .todo, dueDate: today, createdAt: DateHelper.timeAt(13, 2, on: today)),
                BlockNode(text: "Review notes from [[\(yesterdayTitle)]] before planning [[\(tomorrowTitle)]]", depth: 1, kind: .bullet, createdAt: DateHelper.timeAt(13, 5, on: today)),
            ],
            isPinned: false,
            updatedAt: today
        )

        let yesterdayPage = PageDocument(
            id: DateHelper.pageID(for: yesterday),
            title: yesterdayTitle,
            dateISO: DateHelper.isoString(for: yesterday),
            aliases: [],
            properties: [],
            blocks: [
                BlockNode(text: "Drafted initial outline for [[Q1 Budget]]", depth: 0, kind: .bullet, createdAt: DateHelper.timeAt(9, 20, on: yesterday)),
                BlockNode(text: "Cloudflare Worker relay costs stayed under $5/month", depth: 1, kind: .bullet, createdAt: DateHelper.timeAt(9, 24, on: yesterday)),
                BlockNode(text: "Follow up with [[Marcus]] about TestFlight testers", depth: 0, kind: .todo, isChecked: true, createdAt: DateHelper.timeAt(14, 15, on: yesterday)),
                BlockNode(text: "Reading notes on local-first software #reading", depth: 0, kind: .bullet, createdAt: DateHelper.timeAt(20, 10, on: yesterday)),
                BlockNode(text: "The best mobile capture tool removes every decision between thought and page.", depth: 1, kind: .quote, createdAt: DateHelper.timeAt(20, 14, on: yesterday)),
            ],
            isPinned: false,
            updatedAt: yesterday
        )

        let twoDaysPage = PageDocument(
            id: DateHelper.pageID(for: twoDaysAgo),
            title: twoDaysAgoTitle,
            dateISO: DateHelper.isoString(for: twoDaysAgo),
            aliases: [],
            properties: [],
            blocks: [
                BlockNode(text: "Kicked off [[Atlas Launch]] prep with [[Dana]] and [[Marcus]]", depth: 0, kind: .bullet, createdAt: DateHelper.timeAt(10, 0, on: twoDaysAgo)),
                BlockNode(text: "Lock down scope for v1 sync protocol in [[Relay Spec]]", depth: 1, kind: .todo, isChecked: true, createdAt: DateHelper.timeAt(10, 5, on: twoDaysAgo)),
                BlockNode(text: "Book flights for team offsite [[\(yesterdayTitle)]]", depth: 0, kind: .todo, createdAt: DateHelper.timeAt(16, 40, on: twoDaysAgo)),
            ],
            isPinned: false,
            updatedAt: twoDaysAgo
        )

        let atlas = PageDocument(
            id: "page-atlas",
            title: "Atlas Launch",
            dateISO: nil,
            aliases: ["Atlas"],
            properties: [
                PageProperty(key: "status", value: "In Progress"),
                PageProperty(key: "owner", value: "Marcus"),
                PageProperty(key: "target", value: tomorrowTitle),
            ],
            blocks: [
                BlockNode(text: "Release Milestones", depth: 0, kind: .heading, headingLevel: 2, createdAt: yesterday),
                BlockNode(text: "macOS desktop beta shipped #release", depth: 1, kind: .todo, isChecked: true, createdAt: twoDaysAgo),
                BlockNode(text: "iOS companion redesign prototype", depth: 1, kind: .todo, isChecked: false, createdAt: today),
                BlockNode(text: "Finalize [[Q1 Budget]] sign-off with [[Dana]]", depth: 1, kind: .todo, isChecked: false, createdAt: yesterday),
                BlockNode(text: "Launch Checklist", depth: 0, kind: .heading, headingLevel: 2, createdAt: yesterday),
                BlockNode(text: "Run 2,000-seed sync convergence fuzz", depth: 1, kind: .todo, isChecked: true, createdAt: twoDaysAgo),
                BlockNode(text: "Verify encryption at rest recovery flow", depth: 1, kind: .todo, isChecked: false, createdAt: yesterday),
                BlockNode(text: "Record short demo showing capture → Mac sync", depth: 1, kind: .todo, isChecked: false, createdAt: today),
            ],
            isPinned: true,
            updatedAt: today
        )

        let relay = PageDocument(
            id: "page-relay",
            title: "Relay Spec",
            dateISO: nil,
            aliases: ["Relay"],
            properties: [
                PageProperty(key: "status", value: "Draft"),
                PageProperty(key: "protocol", value: "v2 HTTP + SSE"),
            ],
            blocks: [
                BlockNode(text: "All edits travel as end-to-end encrypted Loro CRDT updates.", depth: 0, kind: .bullet, createdAt: twoDaysAgo),
                BlockNode(text: "Zero plaintext ever touches the relay server.", depth: 1, kind: .bullet, createdAt: twoDaysAgo),
                BlockNode(text: "Snapshots compact history once a page crosses 200 updates", depth: 1, kind: .bullet, createdAt: yesterday),
                BlockNode(text: "Health Check", depth: 0, kind: .heading, headingLevel: 2, createdAt: yesterday),
                BlockNode(text: "GET /v1/graphs/{id}/manifest", depth: 1, kind: .code, createdAt: yesterday),
                BlockNode(text: "Test reconnect after 48h offline queue", depth: 0, kind: .todo, isChecked: false, createdAt: today),
            ],
            isPinned: true,
            updatedAt: yesterday
        )

        let budget = PageDocument(
            id: "page-budget",
            title: "Q1 Budget",
            dateISO: nil,
            aliases: ["Budget"],
            properties: [
                PageProperty(key: "owner", value: "Dana"),
                PageProperty(key: "status", value: "Review"),
            ],
            blocks: [
                BlockNode(text: "Infrastructure", depth: 0, kind: .heading, headingLevel: 2, createdAt: yesterday),
                BlockNode(text: "Cloudflare Workers & R2 storage — estimated $48/quarter", depth: 1, kind: .bullet, createdAt: yesterday),
                BlockNode(text: "Apple Developer Program renewal — $99/year", depth: 1, kind: .bullet, createdAt: twoDaysAgo),
                BlockNode(text: "Open Questions", depth: 0, kind: .heading, headingLevel: 2, createdAt: yesterday),
                BlockNode(text: "Confirm relay region budget with [[Dana]]", depth: 1, kind: .todo, isChecked: false, createdAt: today),
            ],
            isPinned: false,
            updatedAt: yesterday
        )

        let dana = PageDocument(
            id: "page-dana",
            title: "Dana",
            dateISO: nil,
            aliases: [],
            properties: [
                PageProperty(key: "role", value: "Operations & Finance"),
            ],
            blocks: [
                BlockNode(text: "Owns [[Q1 Budget]] and vendor renewals.", depth: 0, kind: .bullet, createdAt: twoDaysAgo),
                BlockNode(text: "Prefers async bullet summaries before Friday syncs.", depth: 0, kind: .bullet, createdAt: twoDaysAgo),
                BlockNode(text: "Share iOS prototype preview link after next build", depth: 0, kind: .todo, isChecked: false, createdAt: today),
            ],
            isPinned: false,
            updatedAt: today
        )

        let marcus = PageDocument(
            id: "page-marcus",
            title: "Marcus",
            dateISO: nil,
            aliases: [],
            properties: [
                PageProperty(key: "role", value: "Product & Release"),
            ],
            blocks: [
                BlockNode(text: "Leading [[Atlas Launch]] rollout and TestFlight feedback.", depth: 0, kind: .bullet, createdAt: twoDaysAgo),
                BlockNode(text: "Loves fast pull-to-search and keyboard-first editing.", depth: 0, kind: .bullet, createdAt: yesterday),
            ],
            isPinned: false,
            updatedAt: yesterday
        )

        let reading = PageDocument(
            id: "page-reading",
            title: "Local-First Notes",
            dateISO: nil,
            aliases: ["Local-first"],
            properties: [
                PageProperty(key: "topic", value: "Architecture"),
            ],
            blocks: [
                BlockNode(text: "Core Principles", depth: 0, kind: .heading, headingLevel: 2, createdAt: twoDaysAgo),
                BlockNode(text: "Data lives on the device first; the network is strictly for sync.", depth: 1, kind: .bullet, createdAt: twoDaysAgo),
                BlockNode(text: "Never block typing on a network round-trip.", depth: 1, kind: .bullet, createdAt: yesterday),
                BlockNode(text: "Reference [[Relay Spec]] for our CRDT snapshot strategy.", depth: 0, kind: .bullet, createdAt: yesterday),
            ],
            isPinned: false,
            updatedAt: twoDaysAgo
        )

        return (
            [todayPage, yesterdayPage, twoDaysPage, atlas, relay, budget, dana, marcus, reading],
            [atlas.id, relay.id, dana.id, budget.id, yesterdayPage.id, marcus.id, reading.id]
        )
    }
}

#endif

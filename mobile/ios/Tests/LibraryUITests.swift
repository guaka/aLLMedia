import XCTest

final class LibraryUITests: XCTestCase {
    private func fixture(_ name: String) throws -> Data {
        let directory = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "fixtures", withExtension: nil))
        return try Data(contentsOf: directory.appendingPathComponent(name))
    }

    private func launch(_ book: String) throws -> XCUIApplication {
        let app = XCUIApplication()
        app.launchEnvironment["TEST_EPUB"] = try fixture(book + ".epub").base64EncodedString()
        app.launch()
        XCTAssertTrue(app.buttons["Books"].waitForExistence(timeout: 10))
        return app
    }

    func testCategoriesSearchAndRemoval() throws {
        let app = try launch("text")
        let episode = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Finale'")).firstMatch
        app.buttons["TV"].tap()
        XCTAssertTrue(episode.waitForExistence(timeout: 5))
        app.buttons["Films"].tap()
        XCTAssertFalse(episode.exists)
        app.buttons["All"].tap()
        let search = app.searchFields.firstMatch
        search.tap()
        search.typeText("unrelated")
        XCTAssertFalse(episode.exists)
        search.buttons.firstMatch.tap()
        search.typeText("finale")
        XCTAssertTrue(episode.waitForExistence(timeout: 5))
        episode.swipeLeft()
        app.buttons["Remove copy"].tap()
        XCTAssertFalse(episode.exists)
    }

    private func read(_ name: String) throws {
        let app = try launch(name)
        app.buttons["Books"].tap()
        let book = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Novel'")).firstMatch
        XCTAssertTrue(book.waitForExistence(timeout: 5))
        book.tap()
        if name == "text" {
            let expected = try JSONDecoder().decode([String].self, from: fixture("expected.json"))
            XCTAssertTrue(app.staticTexts["Introduction"].waitForExistence(timeout: 5))
            let labels = app.scrollViews.staticTexts.allElementsBoundByIndex.map(\.label)
            XCTAssertEqual(labels, expected)
        } else {
            XCTAssertTrue(app.staticTexts["Cannot read this EPUB. Try a smaller, unencrypted book."].waitForExistence(timeout: 5))
        }
        app.navigationBars.buttons.firstMatch.tap()
        XCTAssertTrue(book.waitForExistence(timeout: 5))
    }

    func testOpenBookAndReturn() throws { try read("text") }
    func testRejectEntities() throws { try read("entity") }
    func testRejectOversizedChapter() throws { try read("large") }

    func testResumeBook() throws {
        let app = try launch("scroll")
        app.buttons["Books"].tap()
        let book = app.buttons.matching(NSPredicate(format: "label CONTAINS 'Novel'")).firstMatch
        XCTAssertTrue(book.waitForExistence(timeout: 5))
        book.tap()
        let first = app.staticTexts["Paragraph 0"]
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        app.swipeUp()
        app.swipeUp()
        XCTAssertFalse(first.isHittable)
        let visible = app.scrollViews.staticTexts.allElementsBoundByIndex.filter(\.isHittable)
        let label = try XCTUnwrap(visible.dropFirst().first).label
        app.navigationBars.buttons.firstMatch.tap()
        book.tap()
        XCTAssertTrue(app.staticTexts[label].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts[label].isHittable)
        XCTAssertFalse(first.isHittable)
    }
}

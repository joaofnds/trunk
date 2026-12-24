import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	aReview,
	FIXTURE_REVIEW_ID,
} from "../../__tests__/helpers/review-fixture.js";
import { aReviewId } from "../../__tests__/helpers/review-ids.js";
import {
	commitThread,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import type { Review } from "../../lib/command-replies.js";

const THREADS = [commitThread("t1", "a note")];
const OTHER = aReview({
	id: aReviewId("OTHERRV1"),
	title: "Other review",
	visible_to_agent: true,
});

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

function title(): HTMLElement {
	return screen.getByRole("heading", { level: 1 });
}

function header(): HTMLElement {
	return title().closest("header") as HTMLElement;
}

function button(name: string | RegExp): HTMLElement | null {
	return screen.queryByRole("button", { name });
}

describe("the header of a review", () => {
	it("names it by title, id and state", async () => {
		host.holds({
			threads: THREADS,
			reviews: [aReview({ title: "Watcher review", state: "open" })],
		});

		await host.open();

		expect(title()).toHaveTextContent("Watcher review");
		expect(header()).toHaveTextContent(FIXTURE_REVIEW_ID);
		expect(header()).toHaveTextContent("Open");
	});

	it("says its id once when an older default title holds it too", async () => {
		host.holds({
			threads: THREADS,
			reviews: [aReview({ title: `Review 2026-08-12 · ${FIXTURE_REVIEW_ID}` })],
		});

		await host.open();

		expect(title()).toHaveTextContent(/^Review 2026-08-12$/);
		expect(screen.getByText("2026-08-12")).toHaveClass("whitespace-nowrap");
	});

	it("says it is active and not visible to the agent yet", async () => {
		host.holds({ threads: THREADS });

		await host.open();

		expect(header()).toHaveTextContent("Active");
		expect(header()).toHaveTextContent("Not visible to the agent");
		expect(button("Make active")).toBeNull();
	});
});

describe("renaming a review from its title", () => {
	let field: HTMLInputElement;

	beforeEach(async () => {
		host.holds({ threads: THREADS });
		await host.open();
		await fireEvent.click(
			screen.getByRole("button", { name: aReview().title }),
		);
		await repliesShown();
		field = screen.getByRole("textbox", { name: "Review title" });
	});

	it("selects the whole title in a focused field, ready to type over", () => {
		expect(field).toHaveFocus();
		expect(field).toHaveValue(aReview().title);
		expect([field.selectionStart, field.selectionEnd]).toEqual([
			0,
			aReview().title.length,
		]);
	});

	it("saves the new title on Enter", async () => {
		await fireEvent.input(field, { target: { value: "Renamed" } });

		await fireEvent.keyDown(field, { key: "Enter" });
		await repliesShown();

		expect(host.sent("rename_review")).toEqual([
			{ path: "/repo", reviewId: FIXTURE_REVIEW_ID, title: "Renamed" },
		]);
	});

	it("keeps the title on Escape", async () => {
		await fireEvent.input(field, { target: { value: "Renamed" } });

		await fireEvent.keyDown(field, { key: "Escape" });
		await repliesShown();

		expect(host.commands).not.toContain("rename_review");
		expect(field).not.toBeInTheDocument();
	});
});

async function show(review: Review): Promise<void> {
	host.holds({ threads: THREADS, reviews: [aReview(), review] });
	await host.open();
	await host.pick(review.id);
}

describe("the header of a review that is not the active one", () => {
	beforeEach(() => show(OTHER));

	it("says the agent sees it", () => {
		expect(header()).toHaveTextContent("Visible to the agent");
	});

	it("copies its id from its badge", async () => {
		await press(OTHER.id);

		expect(host.clipboard.text).toBe(OTHER.id);
		expect(toastsShown()).toEqual([
			{ message: `Copied ${OTHER.id}`, kind: "success" },
		]);
	});

	it("offers nothing to send while it holds no batch", () => {
		expect(button(/^Send/)).toBeNull();
	});

	it.each([
		{ action: "Archive", command: "archive_review" as const },
		{ action: "Make active", command: "set_active_review" as const },
	])("changes it with $action", async ({ action, command }) => {
		await fireEvent.click(screen.getByRole("button", { name: action }));
		await repliesShown();

		expect(host.sent(command)).toEqual([{ path: "/repo", reviewId: OTHER.id }]);
	});
});

describe("the header of an archived review", () => {
	const ARCHIVED = { ...OTHER, archived: true, visible_to_agent: false };

	it("says it is archived, and offers only to unarchive it", async () => {
		await show(ARCHIVED);

		expect(header()).toHaveTextContent("Archived");
		expect(button("Unarchive")).toBeInTheDocument();
		expect(button("Make active")).toBeNull();
		expect(button("Archive")).toBeNull();
	});

	it("says the agent cannot see it", async () => {
		await show(ARCHIVED);

		expect(header()).toHaveTextContent("Not visible to the agent");
	});

	it("unarchives it", async () => {
		await show(ARCHIVED);

		await fireEvent.click(screen.getByRole("button", { name: "Unarchive" }));
		await repliesShown();

		expect(host.sent("unarchive_review")).toEqual([
			{ path: "/repo", reviewId: OTHER.id },
		]);
	});

	it("says what it sends waits until it is unarchived", async () => {
		await show({ ...ARCHIVED, pending_count: 1 });

		await fireEvent.click(screen.getByRole("button", { name: "Send 1" }));
		await repliesShown();

		expect(
			screen.getByRole("dialog", { name: `Send ${OTHER.id}?` }),
		).toHaveTextContent(
			"The agent will be able to read and reply to 1 held comment once the review is unarchived. Nothing is deleted.",
		);
	});
});

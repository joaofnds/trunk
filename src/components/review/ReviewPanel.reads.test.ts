import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { aReviewId } from "../../__tests__/helpers/review-ids.js";
import {
	COMMIT_B,
	commitThread,
	lineThread,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import { aSessionCommit } from "../../__tests__/helpers/session-commit-fixture.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import { dismissToast, toasts } from "../../lib/toast.svelte.js";

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

// What reads the reviews lives as long as the tab does, so it records a failure and
// says nothing. The panel is where the user hears of it.
describe("a review that could not be read", () => {
	const SAID = "Failed to load review comments: Repository is not open.";

	beforeEach(async () => {
		host.holds();
		await failToRead();
	});

	async function failToRead(): Promise<void> {
		host.store.refuseToRead({
			code: "store",
			message: "Repository is not open",
		});
		await host.refresh();
	}

	async function read(): Promise<void> {
		host.store.readAgain();
		await host.refresh();
	}

	it("is told to the user", async () => {
		await host.open();

		expect(errorsShown()).toEqual([SAID]);
	});

	it("is told once, however often the same read fails", async () => {
		await host.open();
		dismissToast(toasts.items[0].id);

		await failToRead();
		await failToRead();

		expect(errorsShown()).toEqual([]);
	});

	it("is told again when it fails after a read that worked", async () => {
		await host.open();
		dismissToast(toasts.items[0].id);
		await read();

		await failToRead();

		expect(errorsShown()).toEqual([SAID]);
	});

	it("is not told once it was read", async () => {
		await read();

		await host.open();

		expect(toastsShown()).toEqual([]);
	});
});

// An amend, a rebase or a checkout changes the commits a review holds, and none of
// them tells the panel's store that the reviews changed.
it("reads the review again each time the panel opens", async () => {
	host.holds();
	const first = await host.open();
	first.unmount();
	host.holds({
		commits: [aSessionCommit({ oid: COMMIT_B, summary: "amended commit" })],
	});

	await host.open();

	expect(screen.getByText("amended commit")).toBeInTheDocument();
	expect(screen.queryByText("first commit")).toBeNull();
});

it("empties when the review is deleted in another tab", async () => {
	host.holds({ threads: [lineThread("c1", "a note")] });
	await host.open();
	host.holdsNoReview();

	await host.refresh();

	expect(
		screen.getByRole("heading", { name: "No reviews in this repository" }),
	).toBeInTheDocument();
	expect(screen.queryByText("a note")).toBeNull();
	expect(screen.queryByRole("button", { name: /^Send/ })).toBeNull();
});

describe("a review picked in the reviews list", () => {
	const PICKED = aReview({ id: aReviewId("READYRV1"), title: "Auth review" });

	beforeEach(async () => {
		host.holds({
			reviews: [aReview(), PICKED],
			threads: [commitThread("mine", "on the active review")],
			otherReviews: {
				[PICKED.id]: {
					threads: [commitThread("theirs", "on the picked review")],
					commits: [],
				},
			},
		});
		await host.open();
		await host.pick(PICKED.id);
	});

	it("shows its own threads, not the active review's", () => {
		expect(screen.getByText("on the picked review")).toBeInTheDocument();
		expect(screen.queryByText("on the active review")).toBeNull();
	});

	it("asks where its own threads' code is", () => {
		expect(host.sent("resolve_threads")).toContainEqual({
			path: "/repo",
			reviewId: PICKED.id,
		});
	});
});

it("asks for a file to comment on, in a review without a comment too", async () => {
	const asked: string[] = [];
	host.holds();
	await host.open({ oncommentonfile: () => asked.push("file") });

	await fireEvent.click(
		screen.getByRole("button", { name: /Comment on a file/ }),
	);
	await repliesShown();

	expect(asked).toEqual(["file"]);
});

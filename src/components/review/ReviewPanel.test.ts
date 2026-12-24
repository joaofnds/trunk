import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { makeRef } from "../../__tests__/helpers/factories.js";
import {
	COMMIT_A,
	COMMIT_B,
	commitThread,
	currentFileThread,
	lineThread,
	MAIN,
	ONE_ON_MAIN,
	ReviewPanelHost,
} from "../../__tests__/helpers/review-panel-host.js";
import { aSessionCommit } from "../../__tests__/helpers/session-commit-fixture.js";
import { aLineThread } from "../../__tests__/helpers/thread-fixture.js";
import { FILE_LABEL_STYLE } from "../../lib/files/file-label-style.svelte.js";

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
});

function commit(shortOid: string): HTMLElement {
	return screen.getByRole("listitem", { name: `Commit ${shortOid}` });
}

function namesOf(elements: readonly HTMLElement[]): (string | null)[] {
	return elements.map((element) => element.getAttribute("aria-label"));
}

function commitsShown(): (string | null)[] {
	return namesOf(screen.queryAllByRole("listitem", { name: /^Commit / }));
}

describe("the commits of a review", () => {
	it("are listed, a hand-picked one without a comment included", async () => {
		host.holds();

		await host.open();

		expect(commitsShown()).toEqual(["Commit aaaaaaa", "Commit bbbbbbb"]);
	});

	it("each hold the comments made on them", async () => {
		host.holds({
			threads: [
				lineThread("c1", "note on A", COMMIT_A),
				commitThread("c2", "note on B", COMMIT_B),
			],
		});

		await host.open();

		expect(within(commit("aaaaaaa")).getByText("note on A")).toBeVisible();
		expect(within(commit("bbbbbbb")).getByText("note on B")).toBeVisible();
	});

	it("each count their threads in their own bar", async () => {
		host.holds({
			threads: [
				lineThread("c1", "first on A", COMMIT_A),
				lineThread("c2", "second on A", COMMIT_A),
				commitThread("c3", "note on B", COMMIT_B),
			],
		});

		await host.open();

		const barOf = (shortOid: string) =>
			commit(shortOid).querySelector(".review-group-head");
		expect(barOf("aaaaaaa")).toHaveTextContent("2 threads");
		expect(barOf("bbbbbbb")).toHaveTextContent("1 thread");
	});

	// A snapshot the app added by itself is noise until it holds a comment. A
	// hand-picked commit stays, so its own "Add note" stays with it.
	it("leave out a snapshot of uncommitted work without a comment", async () => {
		host.holds({
			commits: [
				aSessionCommit({ oid: COMMIT_A, is_snapshot: true }),
				aSessionCommit({ oid: COMMIT_B }),
			],
		});

		await host.open();

		expect(commitsShown()).toEqual(["Commit bbbbbbb"]);
	});

	// The user can comment from a diff without adding its commit to the review. What
	// says the commit is gone is the backend's resolution, not its absence here.
	it("include one the review does not hold when a comment is on it", async () => {
		host.holds({ commits: [], threads: [lineThread("c1", "eyes on this")] });

		await host.open();

		expect(within(commit("aaaaaaa")).getByText("eyes on this")).toBeVisible();
		expect(screen.queryByText("(commit gone)")).toBeNull();
		expect(
			screen.queryByRole("heading", {
				name: "This review is active and empty",
			}),
		).toBeNull();
	});

	it("show their notes before the comments on their lines", async () => {
		host.holds({
			threads: [
				lineThread("L1", "line note one"),
				commitThread("C1", "commit note one"),
				lineThread("L2", "line note two"),
				commitThread("C2", "commit note two"),
			],
		});

		const { container } = await host.open();

		expect(
			Array.from(container.querySelectorAll(".comment-card-text")).map(
				(text) => text.textContent,
			),
		).toEqual([
			"commit note one",
			"commit note two",
			"line note one",
			"line note two",
		]);
	});

	it("say how long ago they were written", async () => {
		const clock = new FakeScheduler();
		const twoDaysAgo = clock.wallTimeMs() / 1000 - 2 * 86_400;
		host.holds({
			commits: [
				aSessionCommit({ oid: COMMIT_A, author_timestamp: twoDaysAgo }),
			],
		});

		await host.open({}, clockContext(clock));

		expect(within(commit("aaaaaaa")).getByText("2d ago")).toBeInTheDocument();
	});

	it("say when the repository lost one, and keep its files shut", async () => {
		host.holds({
			commits: [
				aSessionCommit({ oid: COMMIT_A, summary: "gone work", exists: false }),
			],
			threads: [lineThread("c1", "one")],
			lost: { c1: "CommitGone" },
		});

		await host.open();

		const gone = within(commit("aaaaaaa"));
		expect(
			gone.getByText("gone work · commit no longer exists"),
		).toBeInTheDocument();
		expect(
			gone.getByRole("button", { name: "Open src/main.ts" }),
		).toBeDisabled();
	});
});

describe("the branches the commits sit on", () => {
	it("each hold their own commits", async () => {
		host.holds({
			commits: [
				aSessionCommit({
					oid: COMMIT_A,
					lane_ref: makeRef({ short_name: "feature" }),
				}),
				aSessionCommit({ oid: COMMIT_B, lane_ref: MAIN }),
			],
		});

		await host.open();

		const branches = screen.getAllByRole("region", { name: /^Branch / });
		expect(
			branches.map((branch) => [
				branch.getAttribute("aria-label"),
				namesOf(within(branch).getAllByRole("listitem", { name: /^Commit / })),
			]),
		).toEqual([
			["Branch feature", ["Commit aaaaaaa"]],
			["Branch main", ["Commit bbbbbbb"]],
		]);
	});

	it("say which is checked out and how much each holds", async () => {
		host.holds({
			commits: ONE_ON_MAIN,
			threads: [lineThread("c1", "one"), commitThread("c2", "two")],
		});

		await host.open();

		const main = within(screen.getByRole("region", { name: "Branch main" }));
		expect(main.getByText("checked out")).toBeInTheDocument();
		expect(main.getByText("1 commit · 2 threads")).toBeInTheDocument();
	});

	it("leave a commit the graph does not draw under Not on any branch", async () => {
		host.holds({ commits: [aSessionCommit({ oid: COMMIT_A })] });

		await host.open();

		const none = screen.getByRole("region", { name: "Not on any branch" });
		expect(within(none).getByRole("listitem")).toHaveAccessibleName(
			"Commit aaaaaaa",
		);
	});
});

describe("comments on a file as it is now", () => {
	beforeEach(() => {
		host.holds({
			threads: [
				lineThread("c1", "note on A"),
				currentFileThread("cf", "this constant needs a name"),
			],
		});
	});

	it("have a section of their own, not a blank commit's", async () => {
		await host.open();

		const current = screen.getByRole("listitem", {
			name: "Current file content",
		});
		expect(
			within(current).getByRole("button", { name: "Open src/untouched.ts" }),
		).toBeInTheDocument();
		expect(commitsShown()).toEqual(["Commit aaaaaaa", "Commit bbbbbbb"]);
	});

	it("sit under the checked-out branch", async () => {
		await host.open();

		const main = screen.getByRole("region", { name: "Branch main" });
		expect(
			within(main).getByText("Current file content · HEAD"),
		).toBeInTheDocument();
	});

	it("open the file from its path", async () => {
		const opened: string[] = [];
		await host.open({ onopenfile: (path) => opened.push(path) });

		await fireEvent.click(
			screen.getByRole("button", { name: "Open src/untouched.ts" }),
		);

		expect(opened).toEqual(["src/untouched.ts"]);
	});
});

describe("the files of a commit", () => {
	it("head their threads with their path, which opens the topmost one", async () => {
		const jumps: string[] = [];
		const topmost = aLineThread({
			commitOid: COMMIT_A,
			filePath: "src/main.ts",
			line: 2,
		});
		host.holds({ threads: [lineThread("later", "later"), topmost] });
		await host.open({ onJump: ({ id }) => jumps.push(id) });
		const heading = screen.getByRole("button", { name: "Open src/main.ts" });

		await fireEvent.click(heading);

		expect(heading).toHaveTextContent("main.ts src");
		expect(jumps).toEqual([topmost.id]);
	});

	it("show their path from the repository's root under Full Path", async () => {
		host.holds({ threads: [lineThread("c1", "one")] });

		await host.open(
			{},
			new Map([[FILE_LABEL_STYLE, { current: "full-path" }]]),
		);

		expect(
			screen.getByRole("button", { name: "Open src/main.ts" }),
		).toHaveTextContent("src/main.ts");
	});

	it("keep their path pinned under their commit as the threads scroll", async () => {
		host.holds({ threads: [lineThread("c1", "one")] });

		const { container } = await host.open();
		container.style.setProperty("--bar-h", "32px");

		const bar = screen
			.getByRole("button", { name: "Open src/main.ts" })
			.closest(".review-file-head");
		expect(bar).toHaveStyle({ position: "sticky", top: "64px" });
	});
});

it("scrolls a thread clear of the branch, commit and file bars above it", async () => {
	host.holds({ threads: [lineThread("c1", "one")] });

	const { container } = await host.open();
	container.style.setProperty("--bar-h", "32px");

	expect(container.querySelector(".review-body")).toHaveStyle({
		"scroll-padding-top": "96px",
	});
});

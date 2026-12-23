import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { makeCommit, makeRef } from "../../__tests__/helpers/factories.js";
import { hideColumns } from "../../__tests__/helpers/graph-columns.js";
import {
	MAIN_TIP,
	TWO_COMMITS,
} from "../../__tests__/helpers/graph-commits.js";
import { GraphHost } from "../../__tests__/helpers/graph-host.js";
import { showingCommit } from "../../__tests__/helpers/graph-props.js";
import {
	restoreLayout,
	stubLayout,
} from "../../__tests__/helpers/layout-stub.js";
import { openGraph } from "../../__tests__/helpers/open-graph.js";
import { openReviewComments } from "../../__tests__/helpers/open-review-comments.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { recordScrolls } from "../../__tests__/helpers/scroll-recorder.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import { aThread } from "../../__tests__/helpers/thread-fixture.js";
import type CommitGraph from "./CommitGraph.svelte";

const [FIRST, SECOND] = TWO_COMMITS;

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe("the row of the uncommitted changes", () => {
	const ONE_FILE = {
		new: 0,
		modified: 1,
		deleted: 0,
		renamed: 0,
		typechange: 0,
		conflicted: 0,
	};

	it("shows the summary as it is typed, and reports no new rows", async () => {
		let reports = 0;
		const { props } = openGraph({
			wipCount: 1,
			wipMessage: "fix",
			oncommitschange: () => {
				reports += 1;
			},
		});
		await screen.findByText("first commit");
		reports = 0;

		props.wipMessage = "typed since";

		expect(await screen.findByText("typed since")).toBeInTheDocument();
		expect(reports).toBe(0);
	});

	it("counts another changed file, and reports no new rows", async () => {
		let reports = 0;
		const { props } = openGraph({
			wipCount: 1,
			wipStats: ONE_FILE,
			oncommitschange: () => {
				reports += 1;
			},
		});
		await screen.findByText("first commit");
		reports = 0;

		props.wipCount = 2;
		props.wipStats = { ...ONE_FILE, modified: 2 };

		expect(await screen.findByText("M 2")).toBeInTheDocument();
		expect(reports).toBe(0);
	});
});

describe("the badges that count a commit's comments", () => {
	it("are absent when the filter leaves none, though the review holds some", async () => {
		new StoredReviews(host).seed("/test/repo", {
			review: aReview(),
			threads: [aThread({ commit_oid: FIRST.oid })],
			commits: [],
		});
		const reviewComments = openReviewComments("/test/repo");
		await repliesShown();

		const { container } = openGraph({
			reviewComments,
			commentTallies: new Map(),
		});
		await screen.findByText("first commit");

		expect(container.querySelectorAll(".comment-badge")).toHaveLength(0);
	});

	it("carry each row's own count and tone, the uncommitted changes' too", async () => {
		const { container } = openGraph({
			wipCount: 1,
			commentTallies: new Map([
				[FIRST.oid, { addressed: 2 }],
				["__wip__", { stale: 1 }],
			]),
		});
		await screen.findByText("first commit");

		const [uncommitted, first, ...others] = container.querySelectorAll(
			".comment-badge-pill",
		);

		expect(uncommitted).toHaveTextContent("1");
		expect(uncommitted).toHaveClass("tone-stale");
		expect(first).toHaveTextContent("2");
		expect(first).toHaveClass("tone-addressed");
		expect(others).toEqual([]);
	});
});

describe("the header", () => {
	// The graph opens on a single lane, which is narrower than the word "Graph", so
	// that header shows its icon instead.
	it.each(["Branch/Tag", "Message", "Author", "Date", "SHA"])(
		"names the %s column",
		async (label) => {
			openGraph();

			expect(await screen.findByText(label)).toBeInTheDocument();
		},
	);

	it("is as tall as every panel's header", async () => {
		openGraph();

		const header = await screen.findByTestId("column-header");

		expect(header.parentElement).toHaveClass("h-bar");
	});
});

describe("the list of commits", () => {
	it("takes more than one selected commit", () => {
		openGraph();

		expect(screen.getByRole("listbox")).toHaveAttribute(
			"aria-multiselectable",
			"true",
		);
	});

	it("is a keyed list, which lifts its selected commits in the neutral key fill while it holds the focus", () => {
		openGraph();

		expect(screen.getByRole("listbox")).toHaveClass("keyed-list");
	});

	it("takes the focus back when search closes", async () => {
		const { component } = openGraph();
		await screen.findByText("first commit");
		component.openFind();
		const input = await screen.findByRole("textbox");
		input.focus();

		await fireEvent.keyDown(input, { key: "Escape" });

		expect(screen.getByRole("listbox")).toHaveFocus();
	});

	it("keeps the focus when a row is clicked", async () => {
		openGraph();
		const [row] = await screen.findAllByRole("option");

		row.focus();

		expect(screen.getByRole("listbox")).toHaveFocus();
	});
});

describe("ArrowDown", () => {
	async function pressOnList(init: KeyboardEventInit, wipCount = 0) {
		const selected: string[] = [];
		openGraph({ wipCount, oncommitnavigate: (oid) => selected.push(oid) });
		await screen.findByText("first commit");
		await fireEvent.keyDown(screen.getByRole("listbox"), init);

		return selected;
	}

	it("selects the first commit", async () => {
		const selected = await pressOnList({ key: "ArrowDown" });

		expect(selected).toEqual([FIRST.oid]);
	});

	// With no commit selected the staging panel shows the uncommitted changes, so
	// their row is where the arrow keys start from.
	it("moves from the uncommitted changes to the first commit", async () => {
		const selected = await pressOnList({ key: "ArrowDown" }, 1);

		expect(selected).toEqual([FIRST.oid]);
	});

	it.each([
		{ modifier: "Cmd", held: { metaKey: true } },
		{ modifier: "Shift", held: { shiftKey: true } },
		{ modifier: "Alt", held: { altKey: true } },
	])("leaves the selection alone while $modifier is held", async ({ held }) => {
		const selected = await pressOnList({ key: "ArrowDown", ...held });

		expect(selected).toEqual([]);
	});
});

// A row drops its graph cell when the column is hidden, so the message slides into
// the band the lanes were painted in.
describe("the lanes", () => {
	it("mark each commit with a dot", async () => {
		const { container } = openGraph();

		await waitFor(() =>
			expect(container.querySelectorAll(".overlay-dots circle")).toHaveLength(
				2,
			),
		);
	});

	it("are not drawn while the Graph column is hidden", async () => {
		hideColumns(host, "graph");
		const { container } = openGraph();
		await screen.findByText("first commit");
		await repliesShown();

		expect(
			container.querySelectorAll(".overlay-dots, .overlay-paths"),
		).toHaveLength(0);
	});
});

describe("the row of uncommitted changes", () => {
	async function uncommittedRow(
		props: Partial<ComponentProps<typeof CommitGraph>> = {},
	) {
		openGraph({ wipCount: 1, ...props });
		await screen.findByText("first commit");

		return screen.getByText("// WIP").closest("[data-testid=commit-row]");
	}

	it("shows as selected while no commit is", async () => {
		const row = await uncommittedRow();

		expect(row).toHaveAttribute("aria-selected", "true");
	});

	it("shows as unselected while a commit is", async () => {
		const row = await uncommittedRow(showingCommit(FIRST.oid));

		expect(row).toHaveAttribute("aria-selected", "false");
	});

	it("shows as unselected while two commits are compared", async () => {
		const row = await uncommittedRow({
			compareOids: new Set([FIRST.oid, SECOND.oid]),
		});

		expect(row).toHaveAttribute("aria-selected", "false");
	});
});

describe("a commit's row", () => {
	async function rowOnMain(
		props: Partial<ComponentProps<typeof CommitGraph>> = {},
	) {
		host.seedCommits([{ ...FIRST, lane_ref: makeRef({ short_name: "main" }) }]);
		openGraph(props);
		await repliesShown();

		return screen.findByTestId("commit-row");
	}

	it("is an option of the list", async () => {
		const row = await rowOnMain();

		expect(screen.getByRole("listbox")).toContainElement(row);
		expect(row).toHaveAttribute("role", "option");
	});

	it("shows as selected while its commit is", async () => {
		const row = await rowOnMain(showingCommit(FIRST.oid));

		expect(row).toHaveAttribute("aria-selected", "true");
	});

	it("names its lane while the pointer is on it", async () => {
		const row = await rowOnMain();

		await fireEvent.mouseEnter(row);

		expect(screen.getByText(/^main/)).toBeInTheDocument();
	});

	it("stops naming the lane once the pointer leaves", async () => {
		const row = await rowOnMain();
		await fireEvent.mouseEnter(row);

		await fireEvent.mouseLeave(row);

		expect(screen.queryByText(/^main/)).not.toBeInTheDocument();
	});

	it("fades the lane's name through its colour, which paints in place at any zoom", async () => {
		const row = await rowOnMain();

		await fireEvent.mouseEnter(row);

		expect(screen.getByText(/^main/).style.color).toMatch(
			/^color-mix\(in oklch, var\(--lane-\d\) 50%, transparent\)$/,
		);
	});

	it("gives the lane's name nothing to press", async () => {
		const row = await rowOnMain();

		await fireEvent.mouseEnter(row);

		expect(
			screen.queryByRole("button", { name: /^main/ }),
		).not.toBeInTheDocument();
	});
});

describe("where the graph opens", () => {
	// openingScrollTop's own tests pin the arithmetic. This pins that the graph opens
	// through it, with HEAD far enough down that centring it would scroll the row of
	// uncommitted changes off the top.
	it("is the top while HEAD's row is on the first screen", async () => {
		onTestFinished(restoreLayout);
		stubLayout({ width: 900, height: 600 });
		const scrolls = recordScrolls();
		const tips = Array.from({ length: 12 }, (_, i) =>
			makeCommit({ oid: `${i}`.padStart(40, "c") }),
		);
		host.seedCommits([...tips, { ...MAIN_TIP, in_head_chain: true }]);

		openGraph({ wipCount: 1 });

		await waitFor(() => expect(scrolls).not.toEqual([]));
		expect(scrolls.map(({ top }) => top)).toEqual([0]);
	});
});

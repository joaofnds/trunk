import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { commentPills } from "../../__tests__/helpers/comment-pills.js";
import { makeCommit } from "../../__tests__/helpers/factories.js";
import { FakeGraphSelection } from "../../__tests__/helpers/fake-graph-selection.svelte.js";
import { FakeWipRow } from "../../__tests__/helpers/fake-wip-row.svelte.js";
import { GraphHost } from "../../__tests__/helpers/graph/graph-host.js";
import {
	FIRST,
	openRowOnMain,
	openUncommittedRow,
	pressOnList,
} from "../../__tests__/helpers/graph/opened-rows.js";
import { columnsHiding } from "../../__tests__/helpers/graph-columns.js";
import {
	MAIN_TIP,
	TWO_COMMITS,
} from "../../__tests__/helpers/graph-commits.js";
import {
	GRAPH_DOTS,
	GRAPH_LANES,
} from "../../__tests__/helpers/graph-layers.js";
import { stubLayout } from "../../__tests__/helpers/layout-stub.js";
import {
	openGraph,
	openReadGraph,
} from "../../__tests__/helpers/open-graph.js";
import { openReviewComments } from "../../__tests__/helpers/open-review-comments.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { aReview } from "../../__tests__/helpers/review-fixture.js";
import { recordScrolls } from "../../__tests__/helpers/scroll-recorder.js";
import { StoredReviews } from "../../__tests__/helpers/stored-reviews.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import CommitGraph from "./CommitGraph.svelte";

const SECOND = TWO_COMMITS[1];

let host: GraphHost;

beforeEach(() => {
	host = GraphHost.untilTestEnds();
});

describe(CommitGraph, () => {
	it("says a repository has no commits yet", async () => {
		host.seedCommits([]);

		await openReadGraph();

		expect(screen.getByText("No commits yet")).toBeVisible();
	});

	it("lists the uncommitted changes alone before the first commit", async () => {
		host.seedCommits([]);

		await openReadGraph({ wipCount: 1 });

		expect(screen.getByText("// WIP")).toBeVisible();
		expect(screen.queryByText("No commits yet")).toBeNull();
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

		it("shows the summary as it is typed, and lists the same rows", async () => {
			const wip = new FakeWipRow({ summary: "fix" });
			const { pages } = openGraph({ wipCount: 1, wip });
			await screen.findByText("first commit");
			const { rows } = pages;

			wip.summary = "typed since";

			expect(await screen.findByText("typed since")).toBeInTheDocument();
			expect(pages.rows).toBe(rows);
		});

		it("counts another changed file, and lists the same rows", async () => {
			const wip = new FakeWipRow({ stats: ONE_FILE });
			const { props, pages } = openGraph({ wipCount: 1, wip });
			await screen.findByText("first commit");
			const { rows } = pages;

			props.wipCount = 2;
			wip.stats = { ...ONE_FILE, modified: 2 };

			expect(await screen.findByText("M 2")).toBeInTheDocument();
			expect(pages.rows).toBe(rows);
		});
	});

	describe("the badges that count a commit's comments", () => {
		it("are absent when the filter leaves none, though the review holds some", async () => {
			new StoredReviews(host).seed("/test/repo", {
				review: aReview(),
				threads: [new ThreadBuilder({ commit_oid: FIRST.oid }).build()],
				commits: [],
			});
			const reviewComments = openReviewComments("/test/repo");
			await repliesShown();

			openGraph({
				reviewComments,
				commentTallies: { byCommit: new Map(), uncommitted: {} },
			});
			await screen.findByText("first commit");

			expect(screen.queryByTestId("comment-badge")).toBeNull();
		});

		it("carry each row's own count and tone, the uncommitted changes' too", async () => {
			const { container } = openGraph({
				wipCount: 1,
				commentTallies: {
					byCommit: new Map([[FIRST.oid, { addressed: 2 }]]),
					uncommitted: { stale: 1 },
				},
			});
			await screen.findByText("first commit");

			expect(commentPills(container)).toEqual(["1 stale", "2 addressed"]);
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
		it("selects the first commit", async () => {
			const selected = await pressOnList({ key: "ArrowDown" });

			expect(selected).toEqual([FIRST.oid]);
		});

		it("moves from the uncommitted changes to the first commit", async () => {
			const selected = await pressOnList({ key: "ArrowDown" }, 1);

			expect(selected).toEqual([FIRST.oid]);
		});

		it.each([
			{ modifier: "Cmd", held: { metaKey: true } },
			{ modifier: "Shift", held: { shiftKey: true } },
			{ modifier: "Alt", held: { altKey: true } },
		])(
			"leaves the selection alone while $modifier is held",
			async ({ held }) => {
				const selected = await pressOnList({ key: "ArrowDown", ...held });

				expect(selected).toEqual([]);
			},
		);
	});

	describe("the lanes", () => {
		it("mark each commit with a dot", async () => {
			const { container } = openGraph();

			await waitFor(() =>
				expect(container.querySelectorAll(`${GRAPH_DOTS} circle`)).toHaveLength(
					2,
				),
			);
		});

		it("are not drawn while the Graph column is hidden", async () => {
			const { container } = openGraph({
				columnVisibility: columnsHiding("graph"),
			});
			await screen.findByText("first commit");
			await repliesShown();

			expect(
				container.querySelectorAll(`${GRAPH_DOTS}, ${GRAPH_LANES}`),
			).toHaveLength(0);
		});
	});

	describe("the row of uncommitted changes", () => {
		it("shows as selected while no commit is", async () => {
			const row = await openUncommittedRow();

			expect(row).toHaveAttribute("aria-selected", "true");
		});

		it("shows as unselected while a commit is", async () => {
			const row = await openUncommittedRow({
				selection: FakeGraphSelection.of(FIRST.oid),
			});

			expect(row).toHaveAttribute("aria-selected", "false");
		});

		it("shows as unselected while two commits are compared", async () => {
			const row = await openUncommittedRow({
				selection: FakeGraphSelection.comparing(FIRST.oid, SECOND.oid),
			});

			expect(row).toHaveAttribute("aria-selected", "false");
		});
	});

	describe("a commit's row", () => {
		it("is an option of the list", async () => {
			const row = await openRowOnMain(host);

			expect(screen.getByRole("listbox")).toContainElement(row);
			expect(row).toHaveAttribute("role", "option");
		});

		it("shows as selected while its commit is", async () => {
			const row = await openRowOnMain(host, {
				selection: FakeGraphSelection.of(FIRST.oid),
			});

			expect(row).toHaveAttribute("aria-selected", "true");
		});

		it("names its lane while the pointer is on it", async () => {
			const row = await openRowOnMain(host);

			await fireEvent.mouseEnter(row);

			expect(screen.getByText(/^main/)).toBeInTheDocument();
		});

		it("stops naming the lane once the pointer leaves", async () => {
			const row = await openRowOnMain(host);
			await fireEvent.mouseEnter(row);

			await fireEvent.mouseLeave(row);

			expect(screen.queryByText(/^main/)).not.toBeInTheDocument();
		});

		it("fades the lane's name through its colour, which paints in place at any zoom", async () => {
			const row = await openRowOnMain(host);

			await fireEvent.mouseEnter(row);

			expect(screen.getByText(/^main/).style.color).toMatch(
				/^color-mix\(in oklch, var\(--lane-\d\) 50%, transparent\)$/,
			);
		});

		it("gives the lane's name nothing to press", async () => {
			const row = await openRowOnMain(host);

			await fireEvent.mouseEnter(row);

			expect(
				screen.queryByRole("button", { name: /^main/ }),
			).not.toBeInTheDocument();
		});
	});

	describe("where the graph opens", () => {
		it("is the top while HEAD's row is on the first screen", async () => {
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
});

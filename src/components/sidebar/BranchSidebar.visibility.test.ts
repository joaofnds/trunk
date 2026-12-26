import { screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	makeBranch,
	makeCommit,
	makeRemoteBranch,
	makeStash,
} from "../../__tests__/helpers/factories.js";
import { FakeRepositoryChanges } from "../../__tests__/helpers/fake-repository-changes.svelte.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import { Sidebar } from "../../__tests__/helpers/sidebar/sidebar.js";
import type { GraphResponse } from "../../lib/command-replies.js";
import { EVERYTHING_VISIBLE } from "../../lib/refs/ref-visibility.js";
import BranchSidebar from "./BranchSidebar.svelte";

const HIDDEN_TOPIC = {
	"/test/repo": { hiddenRefs: ["refs/heads/topic"], hiddenStashes: [] },
};
const DISK_FULL = { code: "io_error", message: "disk full" } as const;
const laidOut: GraphResponse = graphOf(
	[makeCommit({ oid: "laid-out-again" })],
	{ revision: 2 },
);
const refs = {
	local: [makeBranch("main", { is_head: true }), makeBranch("topic")],
	stashes: [makeStash(0, { oid: "abc123" })],
};

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.seedResponse("set_ref_visibility", laidOut);
});

describe(BranchSidebar, () => {
	it("lays the graph out without a ref once it is hidden", async () => {
		const graphs: GraphResponse[] = [];
		const sidebar = Sidebar.show(host, {
			refs,
			props: { onlaidout: (graph) => graphs.push(graph) },
		});

		await sidebar.press("Hide topic");

		await waitFor(() => expect(graphs).toEqual([laidOut]));
		expect(host.sent("set_ref_visibility")).toEqual([
			expect.objectContaining({
				path: "/test/repo",
				visibility: { hiddenRefs: ["refs/heads/topic"], hiddenStashes: [] },
			}),
		]);
	});

	it("hides a stash by its commit, since its name changes", async () => {
		const sidebar = Sidebar.show(host, { refs });
		await sidebar.pressSection("Stashes (1)");

		await sidebar.press("Hide stash@{0}");

		await waitFor(() =>
			expect(host.sent("set_ref_visibility")).toEqual([
				expect.objectContaining({
					visibility: { hiddenRefs: [], hiddenStashes: ["abc123"] },
				}),
			]),
		);
	});

	it("asks for as many rows as the graph already holds", async () => {
		const sidebar = Sidebar.show(host, {
			refs,
			props: { loadedRows: 400 },
		});

		await sidebar.press("Hide topic");

		await waitFor(() =>
			expect(host.sent("set_ref_visibility")).toEqual([
				expect.objectContaining({ loaded: 400 }),
			]),
		);
	});

	it("saves what is hidden for the repository", async () => {
		const sidebar = Sidebar.show(host, { refs });

		await sidebar.press("Hide topic");

		await waitFor(() =>
			expect(host.preferences.get("ref_visibility")).toEqual(HIDDEN_TOPIC),
		);
	});

	it("keeps a hidden ref listed", async () => {
		host.preferences.set("ref_visibility", HIDDEN_TOPIC);

		Sidebar.show(host, { refs });

		expect(await screen.findByLabelText("Show topic")).toBeInTheDocument();
		expect(screen.getByText("topic")).toBeInTheDocument();
	});

	it("draws a branch hidden before as shown once it is checked out", async () => {
		host.preferences.set("ref_visibility", HIDDEN_TOPIC);

		Sidebar.show(host, {
			refs: { local: [makeBranch("topic", { is_head: true })] },
		});
		await repliesShown();

		expect(screen.getByTestId("branch-row")).toHaveAttribute(
			"data-hidden",
			"false",
		);
	});

	it("offers no toggle on the checked-out branch", async () => {
		Sidebar.show(host, { refs });

		await screen.findByLabelText("Hide topic");
		expect(screen.queryByLabelText("Hide main")).not.toBeInTheDocument();
	});

	it("keeps the graph without the ref when the hidden set cannot be saved", async () => {
		host.refuses("prefs_set", DISK_FULL);
		const graphs: GraphResponse[] = [];
		const sidebar = Sidebar.show(host, {
			refs,
			props: { onlaidout: (graph) => graphs.push(graph) },
		});

		await sidebar.press("Hide topic");

		await waitFor(() =>
			expect(toastsShown()).toEqual([
				{ message: "Could not save which refs are hidden", kind: "error" },
			]),
		);
		expect(graphs).toEqual([laidOut]);
		expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
	});

	describe("for a whole section", () => {
		it("hides every ref but the checked-out branch", async () => {
			const sidebar = Sidebar.show(host, { refs });
			await screen.findByLabelText("Hide topic");

			await sidebar.press("Hide all Local refs");

			await waitFor(() =>
				expect(host.sent("set_ref_visibility")).toEqual([
					expect.objectContaining({
						visibility: { hiddenRefs: ["refs/heads/topic"], hiddenStashes: [] },
					}),
				]),
			);
			expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
		});

		it("leaves each row to be shown again on its own", async () => {
			const sidebar = Sidebar.show(host, { refs });
			await screen.findByLabelText("Hide topic");
			await sidebar.press("Hide all Local refs");

			await sidebar.press("Show topic");

			expect(await screen.findByLabelText("Hide topic")).toBeInTheDocument();
		});

		it("shows every ref under it", async () => {
			host.preferences.set("ref_visibility", HIDDEN_TOPIC);
			const sidebar = Sidebar.show(host, { refs });

			await sidebar.press("Show all Local refs");

			await waitFor(() =>
				expect(host.sent("set_ref_visibility").at(-1)).toEqual(
					expect.objectContaining({
						visibility: { hiddenRefs: [], hiddenStashes: [] },
					}),
				),
			);
			expect(screen.getByLabelText("Hide topic")).toBeInTheDocument();
		});
	});

	describe("while the filter holds a text", () => {
		it("hides only the branches of a remote that match", async () => {
			const sidebar = Sidebar.show(host, {
				refs: {
					remote: [
						makeRemoteBranch("origin", "main"),
						makeRemoteBranch("origin", "topic"),
					],
				},
			});
			await sidebar.pressSection("Remote (2)");
			await sidebar.search("topic");

			await sidebar.press("Hide matching origin branches");

			await waitFor(() =>
				expect(host.preferences.get("ref_visibility")).toEqual({
					"/test/repo": {
						...EVERYTHING_VISIBLE,
						hiddenRefs: ["refs/remotes/origin/topic"],
					},
				}),
			);
		});

		it.each(["absent", "main"])(
			"offers no toggle for a section with no match to hide (%s)",
			async (text) => {
				const sidebar = Sidebar.show(host, { refs: { local: refs.local } });
				await screen.findByLabelText("Hide topic");

				await sidebar.search(text);

				expect(
					screen.queryByTestId("branch-section-visibility-btn"),
				).toBeNull();
			},
		);
	});

	describe("on opening a repository", () => {
		it("lays the graph out without what was hidden before", async () => {
			host.preferences.set("ref_visibility", HIDDEN_TOPIC);

			Sidebar.show(host, { refs });

			await waitFor(() =>
				expect(host.sent("set_ref_visibility")).toEqual([
					expect.objectContaining({
						path: "/test/repo",
						visibility: { hiddenRefs: ["refs/heads/topic"], hiddenStashes: [] },
					}),
				]),
			);
		});

		it("leaves the graph alone when nothing is hidden", async () => {
			let settled = 0;

			Sidebar.show(host, {
				refs,
				props: { onhiddenknown: () => settled++ },
			});

			await waitFor(() => expect(settled).toBe(1));
			expect(host.count("set_ref_visibility")).toBe(0);
		});

		it("waits for the view to listen before laying the graph out", async () => {
			host.preferences.set("ref_visibility", HIDDEN_TOPIC);
			let settled = 0;
			const changes = new FakeRepositoryChanges();
			changes.listening = false;
			Sidebar.show(host, {
				refs,
				props: { onhiddenknown: () => settled++ },
				changes,
			});
			await repliesShown();
			const beforeListening = host.count("set_ref_visibility");

			changes.listening = true;

			await waitFor(() => expect(settled).toBe(1));
			expect(beforeListening).toBe(0);
			expect(host.count("set_ref_visibility")).toBe(1);
		});

		it("lets the graph load when the hidden set cannot be read", async () => {
			host.answers("prefs_get", ({ key }) => {
				if (key === "ref_visibility") throw DISK_FULL;

				return null;
			});
			let settled = 0;

			Sidebar.show(host, {
				refs,
				props: { onhiddenknown: () => settled++ },
			});

			await waitFor(() => expect(settled).toBe(1));
			expect(toastsShown()).toEqual([
				{ message: "Could not load which refs are hidden", kind: "error" },
			]);
		});
	});

	describe("when what was hidden before could not be restored", () => {
		const HIDDEN_OTHER = {
			"/test/repo": { hiddenRefs: ["refs/heads/other"], hiddenStashes: [] },
		};
		const HIDDEN_BOTH = {
			"/test/repo": {
				hiddenRefs: ["refs/heads/other", "refs/heads/topic"],
				hiddenStashes: [],
			},
		};

		beforeEach(() => host.preferences.set("ref_visibility", HIDDEN_OTHER));

		it("keeps it hidden with the next ref, once the saved set can be read", async () => {
			host.refusesNext(
				"prefs_get",
				DISK_FULL,
				({ key }) => key === "ref_visibility",
			);
			const sidebar = Sidebar.show(host, { refs });
			await waitFor(() => expect(toastsShown()).toHaveLength(1));

			await sidebar.press("Hide topic");

			await waitFor(() =>
				expect(host.preferences.get("ref_visibility")).toEqual(HIDDEN_BOTH),
			);
			expect(host.sent("set_ref_visibility").at(-1)).toEqual(
				expect.objectContaining({ visibility: HIDDEN_BOTH["/test/repo"] }),
			);
		});

		it("keeps it hidden with the next ref, once the graph can be laid out", async () => {
			host.refusesNext("set_ref_visibility", DISK_FULL);
			const sidebar = Sidebar.show(host, { refs });
			await waitFor(() => expect(toastsShown()).toHaveLength(1));

			await sidebar.press("Hide topic");

			await waitFor(() =>
				expect(host.preferences.get("ref_visibility")).toEqual(HIDDEN_BOTH),
			);
		});

		it("hides nothing more while the saved set cannot be read", async () => {
			host.answers("prefs_get", ({ key }) => {
				if (key === "ref_visibility") throw DISK_FULL;

				return null;
			});
			const sidebar = Sidebar.show(host, { refs });
			await waitFor(() => expect(toastsShown()).toHaveLength(1));

			await sidebar.press("Hide topic");

			expect(await screen.findByLabelText("Hide topic")).toBeInTheDocument();
			expect(host.count("set_ref_visibility")).toBe(0);
			expect(host.preferences.get("ref_visibility")).toEqual(HIDDEN_OTHER);
		});
	});
});

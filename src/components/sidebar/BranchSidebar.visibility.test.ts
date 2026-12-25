import { screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	makeBranch,
	makeCommit,
	makeStash,
} from "../../__tests__/helpers/factories.js";
import { FakeRepositoryChanges } from "../../__tests__/helpers/fake-repository-changes.svelte.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import { Sidebar } from "../../__tests__/helpers/sidebar.js";
import type { GraphResponse } from "../../lib/command-replies.js";

const HIDDEN_TOPIC = {
	"/test/repo": { hiddenRefs: ["refs/heads/topic"], hiddenStashes: [] },
};
const DISK_FULL = { code: "io_error", message: "disk full" } as const;
const laidOut: GraphResponse = {
	commits: [makeCommit({ oid: "laid-out-again" })],
	max_columns: 1,
	has_more: false,
	revision: 2,
	checked: true,
};
const refs = {
	local: [makeBranch("main", { is_head: true }), makeBranch("topic")],
	stashes: [makeStash(0, { oid: "abc123" })],
};

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.seedResponse("set_ref_visibility", laidOut);
});

describe("BranchSidebar ref visibility", () => {
	it("lays the graph out without a ref once it is hidden", async () => {
		const graphs: GraphResponse[] = [];
		const sidebar = new Sidebar(host, {
			refs,
			props: { onvisibilitychanged: (graph) => graphs.push(graph) },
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
		const sidebar = new Sidebar(host, { refs });
		await sidebar.openSection("Stashes (1)");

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
		const sidebar = new Sidebar(host, {
			refs,
			props: { loadedRows: () => 400 },
		});

		await sidebar.press("Hide topic");

		await waitFor(() =>
			expect(host.sent("set_ref_visibility")).toEqual([
				expect.objectContaining({ loaded: 400 }),
			]),
		);
	});

	it("saves what is hidden for the repository", async () => {
		const sidebar = new Sidebar(host, { refs });

		await sidebar.press("Hide topic");

		await waitFor(() =>
			expect(host.preferences.get("ref_visibility")).toEqual(HIDDEN_TOPIC),
		);
	});

	it("keeps a hidden ref listed", async () => {
		host.preferences.set("ref_visibility", HIDDEN_TOPIC);

		new Sidebar(host, { refs });

		expect(await screen.findByLabelText("Show topic")).toBeInTheDocument();
		expect(screen.getByText("topic")).toBeInTheDocument();
	});

	it("offers no toggle on the checked-out branch", async () => {
		new Sidebar(host, { refs });

		await screen.findByLabelText("Hide topic");
		expect(screen.queryByLabelText("Hide main")).not.toBeInTheDocument();
	});

	it("keeps the graph without the ref when the hidden set cannot be saved", async () => {
		host.refuses("prefs_set", DISK_FULL);
		const graphs: GraphResponse[] = [];
		const sidebar = new Sidebar(host, {
			refs,
			props: { onvisibilitychanged: (graph) => graphs.push(graph) },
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
			const sidebar = new Sidebar(host, { refs });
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
			const sidebar = new Sidebar(host, { refs });
			await screen.findByLabelText("Hide topic");
			await sidebar.press("Hide all Local refs");

			await sidebar.press("Show topic");

			expect(await screen.findByLabelText("Hide topic")).toBeInTheDocument();
		});

		it("shows every ref under it", async () => {
			host.preferences.set("ref_visibility", HIDDEN_TOPIC);
			const sidebar = new Sidebar(host, { refs });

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

	describe("on opening a repository", () => {
		it("lays the graph out without what was hidden before", async () => {
			host.preferences.set("ref_visibility", HIDDEN_TOPIC);

			new Sidebar(host, { refs });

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

			new Sidebar(host, {
				refs,
				props: { onvisibilityresolved: () => settled++ },
			});

			await waitFor(() => expect(settled).toBe(1));
			expect(host.count("set_ref_visibility")).toBe(0);
		});

		// The push answers with the view's first graph, so a change reported before
		// the view listens would never reach it.
		it("waits for the view to listen before laying the graph out", async () => {
			host.preferences.set("ref_visibility", HIDDEN_TOPIC);
			let settled = 0;
			const changes = new FakeRepositoryChanges();
			changes.listening = false;
			new Sidebar(host, {
				refs,
				props: { onvisibilityresolved: () => settled++ },
				changes,
			});
			await screen.findByLabelText("Show all Local refs");
			await repliesShown();
			const beforeListening = host.count("set_ref_visibility");

			changes.listening = true;

			await waitFor(() => expect(settled).toBe(1));
			expect(beforeListening).toBe(0);
			expect(host.count("set_ref_visibility")).toBe(1);
		});

		// The graph's first page waits for this, so a stuck gate would leave it empty.
		it("lets the graph load when the hidden set cannot be read", async () => {
			host.answers("prefs_get", ({ key }) => {
				if (key === "ref_visibility") throw DISK_FULL;
				return null;
			});
			let settled = 0;

			new Sidebar(host, {
				refs,
				props: { onvisibilityresolved: () => settled++ },
			});

			await waitFor(() => expect(settled).toBe(1));
			expect(toastsShown()).toEqual([
				{ message: "Could not load which refs are hidden", kind: "error" },
			]);
		});
	});
});

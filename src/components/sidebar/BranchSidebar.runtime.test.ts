import {
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
	within,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	installDomPolyfills,
	restoreDomPolyfills,
} from "../../../tests/app/harness/dom.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import {
	makeBranch,
	makeRemoteBranch,
} from "../../__tests__/helpers/factories.js";
import { FakeRepositoryChanges } from "../../__tests__/helpers/fake-repository-changes.svelte.js";
import { aBranchName, aRemoteName } from "../../__tests__/helpers/git-names.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import SidebarOnRefs from "../../__tests__/helpers/sidebar-on-refs.svelte";
import { sidebarOf } from "../../__tests__/helpers/sidebar-props.js";
import type { RebasePreviewTarget } from "../../lib/command-arguments.js";
import type { GraphResponse, RefsResponse } from "../../lib/command-replies.js";
import { EVERYTHING_VISIBLE } from "../../lib/refs/ref-visibility.js";
import { visibilityJobsSettled } from "../../lib/refs/ref-visibility-jobs.js";
import { isStashing } from "../../lib/staging/stash-actions.js";

let host: RepositoryReadHost;
let clock: FakeScheduler;

beforeEach(() => {
	host = new RepositoryReadHost();
	host.install();
	clock = new FakeScheduler();
	installDomPolyfills();
});
afterEach(() => {
	cleanup();
	host.dispose();
	restoreDomPolyfills();
});

function refs(name: string): RefsResponse {
	return {
		local: [makeBranch(name, { is_head: true })],
		remote: [],
		tags: [],
		stashes: [],
	};
}

function graphAtRevision(revision: number): GraphResponse {
	return graphOf([], { revision });
}

describe("BranchSidebar branch creation", () => {
	beforeEach(() => {
		host.seedResponse("list_refs", refs("main"));
		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(),
		});
	});

	it("opens Local and focuses the branch name from its create button", async () => {
		await fireEvent.click(
			await screen.findByRole("button", { name: "Local (1)" }),
		);
		expect(screen.queryByText("main")).not.toBeInTheDocument();

		await fireEvent.click(
			screen.getByRole("button", { name: "Create new branch" }),
		);

		expect(
			screen.queryByRole("textbox", { name: "New branch name" }),
		).toHaveFocus();
		expect(screen.getByText("main")).toBeInTheDocument();
	});

	it("refocuses the open branch name and keeps the draft", async () => {
		const create = await screen.findByRole("button", {
			name: "Create new branch",
		});
		await fireEvent.click(create);
		const input = screen.getByRole("textbox", { name: "New branch name" });
		await fireEvent.input(input, { target: { value: "draft" } });
		create.focus();

		await fireEvent.click(create);

		expect(input).toHaveFocus();
		expect(input).toHaveValue("draft");
	});

	it("waits for a name before it creates", async () => {
		await fireEvent.click(
			await screen.findByRole("button", { name: "Create new branch" }),
		);
		const input = screen.getByRole("textbox", { name: "New branch name" });
		await fireEvent.input(input, { target: { value: "  " } });

		const waiting = screen.getByRole("button", { name: "Create" });

		expect(waiting).toBeDisabled();
	});

	it("creates one branch however often its button is pressed", async () => {
		const created = host.holdNextReply("create_branch");
		await fireEvent.click(
			await screen.findByRole("button", { name: "Create new branch" }),
		);
		const input = screen.getByRole("textbox", { name: "New branch name" });
		await fireEvent.input(input, { target: { value: "topic" } });
		await press("Create");

		await press("Create");

		expect(host.count("create_branch")).toBe(1);
		created.release();
		await waitFor(() => expect(input).not.toBeInTheDocument());
	});

	it("discards the draft when Escape cancels branch creation", async () => {
		const create = await screen.findByRole("button", {
			name: "Create new branch",
		});
		await fireEvent.click(create);
		const input = screen.getByRole("textbox", { name: "New branch name" });
		await fireEvent.input(input, { target: { value: "draft" } });

		await fireEvent.keyDown(input, { key: "Escape" });

		expect(input).not.toBeInTheDocument();
		expect(host.count("create_branch")).toBe(0);
		await fireEvent.click(create);
		expect(
			screen.getByRole("textbox", { name: "New branch name" }),
		).toHaveFocus();
		expect(
			screen.getByRole("textbox", { name: "New branch name" }),
		).toHaveValue("");
	});
});

describe("BranchSidebar stash creation", () => {
	const FIELD = "Stash name";
	let save: ReturnType<RepositoryReadHost["holdNextReply"]>;

	beforeEach(() => {
		host.seedResponse("list_refs", refs("main"));
		save = host.holdNextReply("stash_save");
		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(),
		});
	});

	afterEach(async () => {
		save.release(null);
		await waitFor(() => expect(isStashing("/repo")).toBe(false));
	});

	async function nameTheStash(name: string): Promise<HTMLElement> {
		await fireEvent.click(
			await screen.findByRole("button", { name: "Create new stash" }),
		);
		const field = screen.getByRole("textbox", { name: FIELD });
		await fireEvent.input(field, { target: { value: name } });
		return field;
	}

	it("opens on the stash's name", async () => {
		await fireEvent.click(
			await screen.findByRole("button", { name: "Create new stash" }),
		);

		expect(screen.getByRole("textbox", { name: FIELD })).toHaveFocus();
	});

	it("closes on Escape and makes nothing", async () => {
		const field = await nameTheStash("wip");

		await fireEvent.keyDown(field, { key: "Escape" });

		expect(field).not.toBeInTheDocument();
		expect(host.count("stash_save")).toBe(0);
	});

	it("saves the stash under the typed name", async () => {
		await nameTheStash("wip");

		await press("Stash");

		expect(host.requests.filter(({ cmd }) => cmd === "stash_save")).toEqual([
			{ cmd: "stash_save", args: { path: "/repo", message: "wip" } },
		]);
	});

	describe("while the stash is being made", () => {
		it("holds the stash name still and keeps it readable", async () => {
			const field = await nameTheStash("wip");

			await press("Stash");

			expect(field).toHaveAttribute("readonly");
			expect(field).toBeEnabled();
		});

		it("shows the Stash button as busy rather than unavailable", async () => {
			await nameTheStash("wip");

			await press("Stash");

			const stash = screen.getByRole("button", { name: "Stash" });
			expect(stash).toHaveAttribute("aria-busy", "true");
			expect(stash).toBeEnabled();
		});
	});
});

describe("BranchSidebar remote grouping", () => {
	it.each(["__proto__", "constructor"])(
		"groups and checks out a branch under the remote %s",
		async (remote) => {
			host.seedResponse("list_refs", {
				...refs("main"),
				remote: [makeRemoteBranch(remote, "team/topic")],
			});
			host.seedResponse("checkout_remote_branch", aBranchName("team/topic"));
			render(SidebarOnRefs, {
				props: sidebarOf("/repo"),
				context: clockContext(),
			});
			await fireEvent.click(
				await screen.findByRole("button", { name: "Remote (1)" }),
			);

			await fireEvent.dblClick(
				screen.getByRole("button", { name: "team/topic" }),
			);

			expect(screen.getByTestId("remote-group-subheader")).toHaveTextContent(
				remote,
			);
			expect(host.requests).toContainEqual({
				cmd: "checkout_remote_branch",
				args: { path: "/repo", remoteRef: `refs/remotes/${remote}/team/topic` },
			});
		},
	);

	it("focuses the filter with slash and reveals the matching remote until cleared", async () => {
		host.seedResponse("list_refs", {
			...refs("main"),
			remote: [makeRemoteBranch("origin", "topic")],
		});
		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(),
		});
		const section = await screen.findByRole("button", { name: "Remote (1)" });
		section.focus();
		await fireEvent.keyDown(section, { key: "/" });

		const field = screen.getByRole("textbox", {
			name: "Filter branches, tags, stashes",
		});
		expect(field).toHaveFocus();
		await fireEvent.input(field, { target: { value: "TOPIC" } });
		expect(screen.getByRole("button", { name: "topic" })).toBeVisible();
		await fireEvent.keyDown(field, { key: "Escape" });
		expect(screen.queryByRole("button", { name: "topic" })).toBeNull();
	});

	it("offers to hide only matching branches within a filtered remote", async () => {
		host.seedResponse("list_refs", {
			...refs("main"),
			remote: [
				makeRemoteBranch("origin", "main"),
				makeRemoteBranch("origin", "topic"),
			],
		});
		host.seedResponse("set_ref_visibility", graphAtRevision(1));
		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(),
		});
		await fireEvent.click(await screen.findByText("Remote (2)"));
		await fireEvent.input(
			screen.getByRole("textbox", { name: "Filter branches, tags, stashes" }),
			{
				target: { value: "topic" },
			},
		);
		await fireEvent.click(
			screen.getByRole("button", { name: "Hide matching origin branches" }),
		);
		await waitFor(() =>
			expect(host.preferences.get("ref_visibility")).toEqual({
				"/repo": {
					...EVERYTHING_VISIBLE,
					hiddenRefs: ["refs/remotes/origin/topic"],
				},
			}),
		);
	});

	it("lists the remotes in the order their branches come, numeric names included", async () => {
		host.seedResponse("list_refs", {
			...refs("main"),
			remote: [
				makeRemoteBranch("10", "topic"),
				makeRemoteBranch("origin", "main"),
				makeRemoteBranch("2", "topic"),
				makeRemoteBranch("backup", "main"),
			],
		});
		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(),
		});

		await fireEvent.click(
			await screen.findByRole("button", { name: "Remote (4)" }),
		);

		expect(
			screen
				.getAllByTestId("remote-group-subheader")
				.map((header) => header.textContent?.trim()),
		).toEqual(["10", "origin", "2", "backup"]);
	});
});

describe("BranchSidebar ref navigation", () => {
	it.each([
		["local", "release", "refs/heads/release"],
		["tags", "release", "refs/tags/release"],
		["remote", "release", "refs/remotes/upstream/release"],
		["remote", "standalone", "refs/remotes/standalone"],
	])("selects the %s ref displayed as %s", async (section, name, refName) => {
		const navigated: string[] = [];
		const listedRefs: RefsResponse = {
			local: [makeBranch("release"), makeBranch("upstream/release")],
			remote: [
				makeRemoteBranch("upstream", "release"),
				makeRemoteBranch(null, "standalone"),
			],
			tags: [
				{
					name: "refs/tags/release",
					short_name: "release",
					ref_type: "Tag",
					is_head: false,
					color_index: 0,
				},
			],
			stashes: [],
		};
		host.seedResponse("list_refs", listedRefs);
		render(SidebarOnRefs, {
			props: {
				...sidebarOf("/repo"),
				onrefnavigate: (ref) => navigated.push(ref),
			},
			context: clockContext(clock),
		});
		await fireEvent.click(await screen.findByText("Remote (2)"));
		await fireEvent.click(screen.getByText("Tags (1)"));
		const rows = within(screen.getByTestId(`branch-section-${section}`));

		await fireEvent.click(rows.getByRole("button", { name }));

		expect(navigated).toEqual([refName]);
	});
});

describe("BranchSidebar actions on colliding remote labels", () => {
	const slashless = "refs/remotes/standalone";
	const grouped = "refs/remotes/unknown/standalone";
	const navigated: string[] = [];
	const nextGraph: GraphResponse = graphOf([]);
	const previews: RebasePreviewTarget[] = [];

	beforeEach(async () => {
		navigated.length = 0;
		previews.length = 0;
		host.seedResponse("list_refs", {
			...refs("main"),
			remote: [
				makeRemoteBranch(null, "standalone"),
				makeRemoteBranch("unknown", "standalone"),
			],
		});
		host.seedResponse("checkout_remote_branch", aBranchName("standalone"));
		host.seedResponse("set_ref_visibility", nextGraph);
		render(SidebarOnRefs, {
			props: {
				...sidebarOf("/repo"),
				onrefnavigate: (ref) => navigated.push(ref),
				onopenrebaseeditor: (target) => previews.push(target),
			},
			context: clockContext(),
		});
		await fireEvent.click(await screen.findByText("Remote (2)"));
	});

	it("navigates to the two refs displayed as standalone", async () => {
		const [first, second] = screen.getAllByRole("button", {
			name: "standalone",
		});

		await fireEvent.click(first);
		await fireEvent.click(second);

		expect(navigated).toEqual([slashless, grouped]);
	});

	it("checks out the slashless ref from its row", async () => {
		const [row] = screen.getAllByRole("button", { name: "standalone" });

		await fireEvent.dblClick(row);

		expect(host.requests).toContainEqual({
			cmd: "checkout_remote_branch",
			args: { path: "/repo", remoteRef: slashless },
		});
	});

	it("requests the branch preview for the slashless ref from its menu", async () => {
		const [row] = screen.getAllByRole("button", { name: "standalone" });

		await fireEvent.contextMenu(row);
		await waitFor(() =>
			expect(host.contextMenu.items().length).toBeGreaterThan(0),
		);
		host.contextMenu.choose("Interactive Rebase standalone...");

		expect(previews).toEqual([{ kind: "branch", refName: slashless }]);
	});

	it.each([
		["row", "Hide standalone"],
		["group", "Hide all unknown branches"],
	])("hides each ref from its %s eye", async (_level, label) => {
		const [first, second] = screen.getAllByLabelText(label);
		const firstHide = host.holdNextReply("set_ref_visibility");
		const secondHide = host.holdNextReply("set_ref_visibility");

		await fireEvent.click(first);
		const firstRequest = await firstHide.entered;
		firstHide.release(nextGraph);

		expect(firstRequest.visibility).toEqual({
			hiddenRefs: [slashless],
			hiddenStashes: [],
		});
		await fireEvent.click(second);
		const secondRequest = await secondHide.entered;
		secondHide.release(nextGraph);

		expect(secondRequest.visibility).toEqual({
			hiddenRefs: [slashless, grouped],
			hiddenStashes: [],
		});
	});

	it("marks only the ref it is checking out", async () => {
		const checkout = host.holdNextReply("checkout_remote_branch");
		const rows = screen.getAllByRole("button", { name: "standalone" });

		await fireEvent.dblClick(rows[1]);
		await checkout.entered;

		expect(rows[0]).toHaveTextContent(/^standalone$/);
		expect(rows[1]).toHaveTextContent("standalone …");
		checkout.release(aBranchName("standalone"));
	});

	it("hides both refs from the Remote section eye", async () => {
		const hide = host.holdNextReply("set_ref_visibility");

		await fireEvent.click(screen.getByLabelText("Hide all Remote refs"));
		const request = await hide.entered;
		hide.release(nextGraph);

		expect(request.visibility).toEqual({
			hiddenRefs: [slashless, grouped],
			hiddenStashes: [],
		});
	});
});

describe("BranchSidebar ref menus", () => {
	beforeEach(() => {
		host.seedResponse("list_refs", {
			...refs("main"),
			local: [...refs("main").local, makeBranch("topic")],
			remote: [makeRemoteBranch("origin", "topic")],
		});
		host.seedResponse("list_remotes", [aRemoteName("origin")]);
		host.seedResponse("checkout_remote_branch", aBranchName("topic"));
		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(),
		});
	});

	async function openMenu(row: HTMLElement) {
		await fireEvent.contextMenu(row);
		await waitFor(() =>
			expect(host.contextMenu.items().length).toBeGreaterThan(0),
		);
	}

	async function remoteTopic() {
		await fireEvent.click(await screen.findByText("Remote (1)"));
		return within(screen.getByTestId("branch-section-remote")).getByRole(
			"button",
			{ name: "topic" },
		);
	}

	it("offers a branch what its pill in the graph offers", async () => {
		await openMenu(await screen.findByRole("button", { name: "topic" }));

		expect(host.contextMenu.items().map(({ label }) => label)).toEqual([
			"Checkout topic",
			"Merge topic into main",
			"Rebase main onto topic",
			"Interactive Rebase topic...",
			"Push topic",
			"Rename…",
			"Delete",
		]);
	});

	it("offers a remote branch what its pill in the graph offers", async () => {
		await openMenu(await remoteTopic());

		expect(host.contextMenu.items().map(({ label }) => label)).toEqual([
			"Checkout origin/topic",
			"Merge origin/topic into main",
			"Rebase main onto origin/topic",
			"Interactive Rebase origin/topic...",
			"Delete",
		]);
	});

	it("checks a remote branch out from its menu", async () => {
		await openMenu(await remoteTopic());

		host.contextMenu.choose("Checkout origin/topic");

		await waitFor(() =>
			expect(host.requests).toContainEqual({
				cmd: "checkout_remote_branch",
				args: { path: "/repo", remoteRef: "refs/remotes/origin/topic" },
			}),
		);
	});
});

describe("BranchSidebar ref visibility", () => {
	const hiddenTopic = {
		hiddenRefs: ["refs/heads/topic"],
		hiddenStashes: [],
	};
	beforeEach(() => {
		host.seedResponse("list_refs", {
			...refs("main"),
			local: [...refs("main").local, makeBranch("topic")],
		});
	});

	it("publishes and saves the last click when a hide is still in flight", async () => {
		const hide = host.holdNextReply("set_ref_visibility");
		const show = host.holdNextReply("set_ref_visibility");
		const displayed: number[] = [];
		render(SidebarOnRefs, {
			props: {
				...sidebarOf("/repo"),
				onlaidout: (graph) => displayed.push(graph.revision),
			},
			context: clockContext(),
		});

		await fireEvent.click(await screen.findByLabelText("Hide topic"));
		const hideRequest = await hide.entered;
		await fireEvent.click(screen.getByLabelText("Show topic"));
		const requestsWhileHiding = host.count("set_ref_visibility");
		show.release(graphAtRevision(2));
		hide.release(graphAtRevision(1));
		const showRequest = await show.entered;
		await waitFor(() => {
			expect(displayed.at(-1)).toBe(2);
			expect(host.preferences.get("ref_visibility")).toEqual({
				"/repo": EVERYTHING_VISIBLE,
			});
		});

		expect(screen.getByLabelText("Hide topic")).toBeInTheDocument();
		expect(hideRequest.visibility).toEqual(hiddenTopic);
		expect(showRequest.visibility).toEqual(EVERYTHING_VISIBLE);
		expect(requestsWhileHiding).toBe(1);
	});

	it("lays the graph out once for clicks that end where the first one did", async () => {
		const hide = host.holdNextReply("set_ref_visibility");
		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(),
		});

		await fireEvent.click(await screen.findByLabelText("Hide topic"));
		await hide.entered;
		await fireEvent.click(screen.getByLabelText("Show topic"));
		await fireEvent.click(screen.getByLabelText("Hide topic"));
		hide.release(graphAtRevision(1));
		await visibilityJobsSettled("/repo");

		expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
		expect(host.count("set_ref_visibility")).toBe(1);
	});

	it("saves a change still in flight when its sidebar closes, and shows it nowhere", async () => {
		const hide = host.holdNextReply("set_ref_visibility");
		const displayed: number[] = [];
		const view = render(SidebarOnRefs, {
			props: {
				...sidebarOf("/repo"),
				onlaidout: (graph) => displayed.push(graph.revision),
			},
			context: clockContext(),
		});
		await fireEvent.click(await screen.findByLabelText("Hide topic"));
		await hide.entered;

		view.unmount();
		hide.release(graphAtRevision(1));

		await waitFor(() => {
			expect(host.preferences.get("ref_visibility")).toEqual({
				"/repo": hiddenTopic,
			});
		});
		expect(displayed).toEqual([]);
	});

	it("applies a click made while saved visibility is loading", async () => {
		const stored = { hiddenRefs: [], hiddenStashes: ["older-stash"] };
		const read = host.holdNextReply("prefs_get");
		host.seedResponse("set_ref_visibility", graphAtRevision(1));
		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(),
		});
		await read.entered;

		await fireEvent.click(await screen.findByLabelText("Hide topic"));
		read.release({ "/repo": stored });

		await waitFor(() => {
			expect(host.preferences.get("ref_visibility")).toEqual({
				"/repo": { ...stored, hiddenRefs: hiddenTopic.hiddenRefs },
			});
		});
		expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
	});

	it("honors a Hide click even when the delayed preference already hides that ref", async () => {
		const read = host.holdNextReply("prefs_get");
		const ready = Promise.withResolvers<void>();
		host.seedResponse("set_ref_visibility", graphAtRevision(1));
		render(SidebarOnRefs, {
			props: {
				...sidebarOf("/repo"),
				onhiddenknown: ready.resolve,
			},
			context: clockContext(),
		});
		await read.entered;

		await fireEvent.click(await screen.findByLabelText("Hide topic"));
		read.release({ "/repo": hiddenTopic });
		await ready.promise;

		expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
		expect(host.count("set_ref_visibility")).toBe(1);
	});

	it("restores visibility after a prior sidebar leaves while awaiting its listener", async () => {
		host.preferences.set("ref_visibility", { "/repo": hiddenTopic });
		host.seedResponse("set_ref_visibility", graphAtRevision(1));
		const changes = new FakeRepositoryChanges();
		changes.listening = false;
		const prior = render(SidebarOnRefs, {
			props: { ...sidebarOf("/repo"), changes },
			context: clockContext(),
		});
		await repliesShown();
		const ready = Promise.withResolvers<void>();

		prior.unmount();
		render(SidebarOnRefs, {
			props: {
				...sidebarOf("/repo"),
				onhiddenknown: ready.resolve,
			},
			context: clockContext(),
		});
		await ready.promise;

		expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
		expect(host.count("set_ref_visibility")).toBe(1);
	});

	it("says nothing when the tab closes while its hidden refs are laid out", async () => {
		host.preferences.set("ref_visibility", { "/repo": hiddenTopic });
		const laying = host.holdNextReply("set_ref_visibility");
		const closing = render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(),
		});
		await laying.entered;

		closing.unmount();
		laying.reject({ code: "not_open", message: "Repository not open" });
		await repliesShown();

		expect(errorsShown()).toEqual([]);
	});

	it("restores the eye after a rejected hide so the click can be retried", async () => {
		const rejected = host.holdNextReply("set_ref_visibility");
		host.seedResponse("set_ref_visibility", graphAtRevision(1));
		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(),
		});
		await fireEvent.click(await screen.findByLabelText("Hide topic"));
		await rejected.entered;

		rejected.reject({ code: "graph_changed", message: "Graph changed" });
		await fireEvent.click(await screen.findByLabelText("Hide topic"));

		await waitFor(() => {
			expect(host.preferences.get("ref_visibility")).toEqual({
				"/repo": hiddenTopic,
			});
		});
		expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
	});

	it.each([
		["absent", "Local (0 of 2)", 1],
		["main", "Local (1 of 2)", 0],
	])(
		"counts matches for %s and omits an eye with no eligible refs",
		async (filter, label, emptyMessages) => {
			render(SidebarOnRefs, {
				props: sidebarOf("/repo"),
				context: clockContext(),
			});
			await screen.findByLabelText("Hide topic");

			await fireEvent.input(
				screen.getByRole("textbox", { name: "Filter branches, tags, stashes" }),
				{
					target: { value: filter },
				},
			);

			expect(screen.getByText(label)).toBeInTheDocument();
			expect(screen.queryByTestId("branch-section-visibility-btn")).toBeNull();
			expect(screen.getByLabelText("Create new branch")).toBeEnabled();
			expect(screen.queryAllByText("No matching refs or stashes")).toHaveLength(
				emptyMessages,
			);
		},
	);
});

describe("BranchSidebar when its refs cannot be read", () => {
	it("keeps the refs it read last", async () => {
		const changes = new FakeRepositoryChanges();
		host.seedResponse("list_refs", refs("main"));
		render(SidebarOnRefs, {
			props: { ...sidebarOf("/repo"), changes },
			context: clockContext(clock),
		});
		await screen.findByText("main");
		const failing = host.holdNextReply("list_refs");
		const next = host.holdNextReply("list_refs");
		await changes.complete("refs");
		await failing.entered;
		await changes.complete("refs");

		failing.reject({
			code: "machine_not_connected",
			message: "Not connected to delta.",
		});
		await next.entered;

		expect(screen.getByText("main")).toBeInTheDocument();
	});
});

describe("BranchSidebar when its refs were never read", () => {
	it("says why they cannot be read", async () => {
		host.refuses("list_refs", { code: "io_error", message: "disk not ready" });

		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(clock),
		});
		await repliesShown();

		expect(errorsShown()).toEqual(["disk not ready"]);
	});

	it("leaves a lost connection to the banner that names it", async () => {
		host.refuses("list_refs", {
			code: "machine_not_connected",
			message: "Not connected to delta.",
		});

		render(SidebarOnRefs, {
			props: sidebarOf("/repo"),
			context: clockContext(clock),
		});
		await repliesShown();

		expect(errorsShown()).toEqual([]);
	});
});

describe("BranchSidebar completed commands", () => {
	it("updates refs after a busy read without advancing the refresh timer", async () => {
		const changes = new FakeRepositoryChanges();
		host.seedResponse("list_refs", refs("initial"));
		render(SidebarOnRefs, {
			props: { ...sidebarOf("/repo"), changes },
			context: clockContext(clock),
		});
		await screen.findByText("initial");
		const first = host.holdNextReply("list_refs");
		const second = host.holdNextReply("list_refs");

		await changes.complete("refs");
		await first.entered;
		await changes.complete("refs");
		expect(host.count("list_refs")).toBe(2);
		first.release(refs("older"));
		await second.entered;
		second.release(refs("latest"));

		await screen.findByText("latest");
		expect(screen.queryByText("older")).toBeNull();
		expect(host.count("list_refs")).toBe(3);
	});
});

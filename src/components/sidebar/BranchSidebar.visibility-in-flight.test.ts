import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeBranch } from "../../__tests__/helpers/factories.js";
import { FakeRepositoryChanges } from "../../__tests__/helpers/fake-repository-changes.svelte.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { Sidebar } from "../../__tests__/helpers/sidebar/sidebar.js";
import { hiddenRefsSettled } from "../../lib/refs/hidden-refs.svelte.js";
import { EVERYTHING_VISIBLE } from "../../lib/refs/ref-visibility.js";
import BranchSidebar from "./BranchSidebar.svelte";

const TOPIC_HIDDEN = {
	hiddenRefs: ["refs/heads/topic"],
	hiddenStashes: [],
};
const FIRST_LAYOUT = graphOf([], { revision: 1 });
const SECOND_LAYOUT = graphOf([], { revision: 2 });
const GRAPH_CHANGED = {
	code: "graph_changed",
	message: "Graph changed",
} as const;
const refs = {
	local: [
		makeBranch("main", { is_head: true }),
		makeBranch("topic"),
		makeBranch("release"),
	],
};

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.seedResponse("set_ref_visibility", FIRST_LAYOUT);
});

describe(BranchSidebar, () => {
	describe("pressing a ref's eye while its last press is laid out", () => {
		it("asks for one more layout, of where the last press left it", async () => {
			const hide = host.holdNextReply("set_ref_visibility");
			const sidebar = Sidebar.show(host, { refs });
			await sidebar.press("Hide topic");
			await hide.entered;

			await sidebar.press("Show topic");
			const whileHiding = host.count("set_ref_visibility");
			hide.release(FIRST_LAYOUT);
			await repliesShown();

			expect(whileHiding).toBe(1);
			expect(
				host.sent("set_ref_visibility").map(({ visibility }) => visibility),
			).toEqual([TOPIC_HIDDEN, EVERYTHING_VISIBLE]);
		});

		it("ends on the last press's layout, and saves that", async () => {
			const hide = host.holdNextReply("set_ref_visibility");
			const show = host.holdNextReply("set_ref_visibility");
			const drawn: number[] = [];
			const sidebar = Sidebar.show(host, {
				refs,
				props: { onlaidout: ({ revision }) => drawn.push(revision) },
			});
			await sidebar.press("Hide topic");
			await hide.entered;
			await sidebar.press("Show topic");

			show.release(SECOND_LAYOUT);
			hide.release(FIRST_LAYOUT);
			await repliesShown();

			expect(drawn.at(-1)).toBe(2);
			expect(host.preferences.get("ref_visibility")).toEqual({
				"/test/repo": EVERYTHING_VISIBLE,
			});
			expect(screen.getByLabelText("Hide topic")).toBeInTheDocument();
		});

		it("lays the graph out once when the presses end where the first one did", async () => {
			const hide = host.holdNextReply("set_ref_visibility");
			const sidebar = Sidebar.show(host, { refs });
			await sidebar.press("Hide topic");
			await hide.entered;

			await sidebar.press("Show topic");
			await sidebar.press("Hide topic");
			hide.release(FIRST_LAYOUT);
			await hiddenRefsSettled("/test/repo");

			expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
			expect(host.count("set_ref_visibility")).toBe(1);
		});

		it("keeps a later press when the layout before it is refused", async () => {
			const hide = host.holdNextReply("set_ref_visibility");
			const sidebar = Sidebar.show(host, { refs });
			await sidebar.press("Hide topic");
			await hide.entered;

			await sidebar.press("Hide release");
			hide.reject(GRAPH_CHANGED);
			await repliesShown();

			expect(host.sent("set_ref_visibility").at(-1)?.visibility).toEqual({
				hiddenRefs: ["refs/heads/topic", "refs/heads/release"],
				hiddenStashes: [],
			});
			expect(errorsShown()).toEqual([]);
		});
	});

	describe("pressing a ref's eye while the saved set is being read", () => {
		it("adds the ref to what the saved set hides", async () => {
			const read = host.holdNextReply("prefs_get");
			const sidebar = Sidebar.show(host, { refs });
			await read.entered;

			await sidebar.press("Hide topic");
			read.release({
				"/test/repo": { hiddenRefs: [], hiddenStashes: ["older-stash"] },
			});
			await repliesShown();

			expect(host.preferences.get("ref_visibility")).toEqual({
				"/test/repo": { ...TOPIC_HIDDEN, hiddenStashes: ["older-stash"] },
			});
			expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
		});

		it("hides the ref even when the saved set already does", async () => {
			const read = host.holdNextReply("prefs_get");
			const sidebar = Sidebar.show(host, { refs });
			await read.entered;

			await sidebar.press("Hide topic");
			read.release({ "/test/repo": TOPIC_HIDDEN });
			await repliesShown();

			expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
			expect(host.count("set_ref_visibility")).toBe(1);
		});
	});

	it("shows the ref again when it cannot be hidden, to be pressed once more", async () => {
		host.refusesNext("set_ref_visibility", GRAPH_CHANGED);
		const sidebar = Sidebar.show(host, { refs });
		await sidebar.press("Hide topic");
		await repliesShown();

		await sidebar.press("Hide topic");
		await repliesShown();

		expect(host.count("set_ref_visibility")).toBe(2);
		expect(host.preferences.get("ref_visibility")).toEqual({
			"/test/repo": TOPIC_HIDDEN,
		});
		expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
	});

	describe("when its tab closes", () => {
		it("saves what is still being hidden, and draws it nowhere", async () => {
			const hide = host.holdNextReply("set_ref_visibility");
			const drawn: number[] = [];
			const sidebar = Sidebar.show(host, {
				refs,
				props: { onlaidout: ({ revision }) => drawn.push(revision) },
			});
			await sidebar.press("Hide topic");
			await hide.entered;

			sidebar.close();
			hide.release(FIRST_LAYOUT);
			await repliesShown();

			expect(host.preferences.get("ref_visibility")).toEqual({
				"/test/repo": TOPIC_HIDDEN,
			});
			expect(drawn).toEqual([]);
		});

		it("asks for no rows with the layout that was still to come", async () => {
			const hide = host.holdNextReply("set_ref_visibility");
			const sidebar = Sidebar.show(host, { refs, props: { loadedRows: 400 } });
			await sidebar.press("Hide topic");
			await hide.entered;
			await sidebar.press("Show topic");

			sidebar.close();
			hide.release(FIRST_LAYOUT);
			await repliesShown();

			expect(
				host.sent("set_ref_visibility").map(({ loaded }) => loaded),
			).toEqual([400, 0]);
		});

		it("says nothing of a layout the closing cut off", async () => {
			host.preferences.set("ref_visibility", { "/test/repo": TOPIC_HIDDEN });
			const laying = host.holdNextReply("set_ref_visibility");
			const sidebar = Sidebar.show(host, { refs });
			await laying.entered;

			sidebar.close();
			laying.reject({
				code: "not_open",
				message: "Repository not open: trunk",
			});
			await repliesShown();

			expect(errorsShown()).toEqual([]);
		});

		it("leaves what is hidden to the next one, even before the graph listens", async () => {
			host.preferences.set("ref_visibility", { "/test/repo": TOPIC_HIDDEN });
			const deaf = new FakeRepositoryChanges();
			deaf.listening = false;
			const closing = Sidebar.show(host, { refs, changes: deaf });
			await repliesShown();

			closing.close();
			Sidebar.show(host, { refs });
			await repliesShown();

			expect(screen.getByLabelText("Show topic")).toBeInTheDocument();
			expect(host.count("set_ref_visibility")).toBe(1);
		});
	});
});

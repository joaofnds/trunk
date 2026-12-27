import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { makeFile, makeMergeSides } from "./__tests__/helpers/factories.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import { tabNamed } from "./__tests__/helpers/tab-strip-parts.js";
import App from "./App.svelte";
import { REPO_CHANGE_DELAY_MS } from "./lib/coalesced-task.js";
import { toasts } from "./lib/toast.svelte.js";

const active = { id: "active", repoPath: "/active", repoName: "active" };
const other = { id: "other", repoPath: "/other", repoName: "other" };
const recent = [
	{ name: "other", path: "/other" },
	{ name: "new", path: "/new" },
];
let app: StartupHarness;

beforeEach(async () => {
	app = new StartupHarness([active, other], active.id);
	app.host.preferences.set("recent_repos", recent);
	app.host.preferences.set("tab_groups", {
		groups: [
			{
				id: "work",
				name: "Work",
				color: 2,
				folded: false,
				members: [active.id, other.id],
			},
		],
	});
	app.host.seedResponse("get_status", {
		unstaged: [],
		staged: [],
		conflicted: [makeFile("draft.txt", "Conflicted")],
	});
	app.host.seedResponse("get_merge_sides", makeMergeSides());
	app.start();
	await fireEvent.click(await screen.findByText("draft.txt"));
	await fireEvent.input(
		await screen.findByRole("textbox", { name: "Merge output" }),
		{
			target: { value: "unfinished resolution" },
		},
	);
	await fireEvent.click(
		screen.getByRole("button", { name: "Close merge editor" }),
	);
});

describe(App, () => {
	describe("tabs with unsaved merge output", () => {
		it("keeps the tab and the draft after the editor has been dismissed", async () => {
			await app.close("active");
			await repliesShown();

			expect(app.paths("close_repo")).toEqual([]);
			expect(screen.getByText(/draft.txt in \/active/)).toBeInTheDocument();
			await fireEvent.click(await screen.findByText("draft.txt"));
			expect(
				await screen.findByRole("textbox", { name: "Merge output" }),
			).toHaveValue("unfinished resolution");

			app.host.dialog.confirms();
			await fireEvent.click(
				screen.getByRole("button", { name: "Reset merge selections" }),
			);
			await vi.dynamicImportSettled();
			await repliesShown();
			expect(app.host.dialog.questions).toContain(
				"Discard the text you typed into the output?",
			);
			expect(
				screen.getByRole("textbox", { name: "Merge output" }),
			).not.toHaveValue("unfinished resolution");
			expect(toasts.items).toEqual([]);
			await app.close("active");
			await repliesShown();
			expect(app.paths("close_repo")).toEqual(["/active"]);
		});

		it("rejects a replacement from Ctrl+R but allows switching to another open repository", async () => {
			await app.prepareNextRepository();
			await app.pickRecent("new");
			await repliesShown();
			expect(app.paths("open_repo")).not.toContain("/new");
			expect(
				screen.getByText(/draft.txt in \/active before closing/),
			).toBeInTheDocument();
			expect(app.host.preferences.get("recent_repos")).toEqual(recent);

			app.host.seedResponse("get_status", {
				unstaged: [],
				staged: [],
				conflicted: [],
			});
			await app.pickRecent("other");
			await repliesShown();
			expect(
				screen.getByRole("tab", { selected: true, name: "other" }),
			).toBeInTheDocument();
			await app.activate("active");
			await fireEvent.click(await screen.findByText("draft.txt"));
			expect(
				await screen.findByRole("textbox", { name: "Merge output" }),
			).toHaveValue("unfinished resolution");
		});

		it.each(["Close All", "Close Others"])(
			"blocks %s before it removes any tabs",
			async (action) => {
				await app.prepareNextRepository();
				await app.activate("other");
				await fireEvent.contextMenu(tabNamed("other"));
				await repliesShown();

				app.host.contextMenu.choose(action);
				await repliesShown();

				expect(screen.getByText(/draft.txt in \/active/)).toBeInTheDocument();
				expect(app.paths("close_repo")).toEqual([]);
				expect(tabNamed("other")).toHaveAttribute("aria-selected", "true");
				expect(tabNamed("active")).toBeInTheDocument();
			},
		);

		it("keeps the whole group open when one background tab has a draft", async () => {
			await app.prepareNextRepository();
			await app.activate("other");
			await fireEvent.contextMenu(
				screen.getByRole("button", { name: /^Work,/ }),
			);

			await fireEvent.click(
				screen.getByRole("button", { name: "Close Group" }),
			);
			await repliesShown();

			expect(screen.getByText(/draft.txt in \/active/)).toBeInTheDocument();
			expect(app.paths("close_repo")).toEqual([]);
			expect(tabNamed("other")).toHaveAttribute("aria-selected", "true");
			expect(tabNamed("active")).toBeInTheDocument();
		});

		it("allows closing after recovering and discarding a draft resolved elsewhere", async () => {
			app.host.seedResponse("get_status", {
				unstaged: [],
				staged: [],
				conflicted: [],
			});
			await app.host.emitRepoChanged("/active", {
				kind: "files",
				paths: ["draft.txt"],
			});
			app.clock.advanceBy(REPO_CHANGE_DELAY_MS);
			await repliesShown();
			const recover = screen.getByRole("button", {
				name: "Recover Draft for draft.txt",
			});
			await fireEvent.keyDown(window, {
				key: "w",
				metaKey: true,
				shiftKey: true,
			});
			await repliesShown();
			expect(app.paths("force_close_repo")).toEqual([]);
			expect(screen.getByText(/draft.txt in \/active/)).toBeInTheDocument();

			await fireEvent.click(recover);
			expect(
				await screen.findByRole("textbox", { name: "Previous merge draft" }),
			).toHaveValue("unfinished resolution");
			await fireEvent.click(
				screen.getByRole("button", { name: "Discard Draft" }),
			);
			await app.close("active");
			await repliesShown();
			expect(app.paths("close_repo")).toEqual(["/active"]);
		});
	});
});

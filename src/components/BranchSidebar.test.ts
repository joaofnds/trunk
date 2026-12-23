import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../tests/app/fakes/scheduler.js";
import { makeBranch, makeStash } from "../__tests__/helpers/factories.js";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../__tests__/helpers/shown-toasts.js";
import { Sidebar } from "../__tests__/helpers/sidebar.js";
import { REPO_CHANGE_DELAY_MS } from "../lib/coalesced-task.js";
import { _resetToasts } from "../lib/toast.svelte.js";

const main = makeBranch("main", { is_head: true });

let host: RepositoryReadHost;

beforeEach(() => {
	_resetToasts();
	host = RepositoryReadHost.untilTestEnds();
});

describe("BranchSidebar", () => {
	it("lists the local branches under a heading that counts them", async () => {
		new Sidebar(host, { refs: { local: [main, makeBranch("feature/login")] } });

		expect(await screen.findByText("Local (2)")).toBeInTheDocument();
		expect(screen.getByText("main")).toBeInTheDocument();
		expect(screen.getByText("feature/login")).toBeInTheDocument();
	});

	it("reads the refs of the repository it is given", async () => {
		new Sidebar(host, {
			refs: { local: [main] },
			props: { repoPath: "/my/project" },
		});

		await screen.findByText("main");
		expect(host.sent("list_refs")).toEqual([{ path: "/my/project" }]);
	});

	it("reads the refs once more for the signals that arrive during a read", async () => {
		const scheduler = new FakeScheduler();
		const first = host.holdNextReply("list_refs");
		const sidebar = new Sidebar(host, {
			refs: { local: [main] },
			props: { refreshSignal: 0 },
			scheduler,
		});
		await first.entered;

		await sidebar.update({ refreshSignal: 1 });
		await sidebar.update({ refreshSignal: 2 });
		await sidebar.update({ refreshSignal: 3 });
		const readsWhileBusy = host.count("list_refs");
		first.release({ local: [], remote: [], tags: [], stashes: [] });
		await waitFor(() => expect(scheduler.pending).toBe(1));
		scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

		expect(await screen.findByText("main")).toBeInTheDocument();
		expect(readsWhileBusy).toBe(1);
		expect(host.count("list_refs")).toBe(2);
	});
});

describe("BranchSidebar stash creation", () => {
	it("says to stage first when nothing is staged", async () => {
		host.refuses("stash_save", {
			code: "nothing_to_stash",
			message: "Nothing to stash. Stage changes first.",
		});
		const sidebar = new Sidebar(host, { refs: { local: [main] } });

		await sidebar.press("Create new stash");
		await fireEvent.click(await screen.findByText("Stash"));

		await waitFor(() =>
			expect(toastsShown()).toEqual([
				{ message: "Nothing to stash. Stage changes first.", kind: "error" },
			]),
		);
	});

	it("draws Stash as the small primary action", async () => {
		const sidebar = new Sidebar(host, { refs: { local: [main] } });

		await sidebar.press("Create new stash");

		expect(await screen.findByText("Stash")).toHaveClass(
			"bg-accent",
			"h-control-sm",
		);
	});
});

// jsdom lays nothing out, so these read the declared sizes off the class list.
describe("BranchSidebar stash row", () => {
	beforeEach(async () => {
		const sidebar = new Sidebar(host, {
			refs: { stashes: [makeStash(0, { name: "WIP on main" })] },
		});
		await sidebar.openSection("Stashes (1)");
	});

	// WCAG 2.2 SC 2.5.8 asks for a 24x24 CSS px target.
	it("gives its visibility toggle a 24x24 target", async () => {
		expect(await screen.findByLabelText("Hide stash@{0}")).toHaveClass(
			"min-w-target",
			"min-h-target",
		);
	});

	it("gives the toggle's room to the message while idle", async () => {
		const toggle = await screen.findByLabelText("Hide stash@{0}");

		expect(toggle.parentElement).toHaveClass("hidden", "group-hover:flex");
	});

	it("is as tall as every other row", async () => {
		const row = await screen.findByRole("button", { name: /WIP on main/ });

		expect(row.parentElement).toHaveClass("h-row");
	});

	it("keeps its toggle in the column the other rows' toggles share", async () => {
		const toggle = await screen.findByLabelText("Hide stash@{0}");

		expect(toggle.closest(".pr-2")).toBeInTheDocument();
	});
});

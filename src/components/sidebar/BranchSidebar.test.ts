import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	makeBranch,
	makeRef,
	makeRemoteBranch,
	makeStash,
	refsOf,
} from "../../__tests__/helpers/factories.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { Sidebar } from "../../__tests__/helpers/sidebar/sidebar.js";
import { stubVirtualListLayout } from "../../__tests__/helpers/virtual-list-layout.js";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import BranchSidebar from "./BranchSidebar.svelte";

const NOT_CONNECTED = {
	code: "machine_not_connected",
	message: "Not connected to delta.",
} as const;
const main = makeBranch("main", { is_head: true });
const login = makeBranch("feature/login");

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	stubVirtualListLayout();
});

describe(BranchSidebar, () => {
	it("lists the local branches under a heading that counts them", async () => {
		Sidebar.show(host, { refs: { local: [main, login] } });

		expect(
			await screen.findByRole("button", { name: "Local (2)" }),
		).toBeInTheDocument();
		expect(screen.getByText("main")).toBeInTheDocument();
		expect(screen.getByText("feature/login")).toBeInTheDocument();
	});

	describe("reading the refs", () => {
		it("reads those of the repository it is given", async () => {
			Sidebar.show(host, {
				refs: { local: [main] },
				props: { repoPath: "/my/project" },
			});

			await screen.findByText("main");
			expect(host.sent("list_refs")).toEqual([{ path: "/my/project" }]);
		});

		it("reads them once more for the changes that arrive during a read", async () => {
			const scheduler = new FakeScheduler();
			const first = host.holdNextReply("list_refs");
			const sidebar = Sidebar.show(host, {
				refs: { local: [main] },
				scheduler,
			});
			await first.entered;

			await sidebar.changes.change("refs");
			await sidebar.changes.change("refs");
			await sidebar.changes.change("refs");
			const readsWhileBusy = host.count("list_refs");
			first.release(refsOf());
			await waitFor(() => expect(scheduler.pending).toBe(1));
			scheduler.advanceBy(REPO_CHANGE_DELAY_MS);

			expect(await screen.findByText("main")).toBeInTheDocument();
			expect(readsWhileBusy).toBe(1);
			expect(host.count("list_refs")).toBe(2);
		});

		it("waits for no timer after a command that ended during a read", async () => {
			const scheduler = new FakeScheduler();
			const sidebar = Sidebar.show(host, {
				refs: { local: [main] },
				scheduler,
			});
			await screen.findByText("main");
			const first = host.holdNextReply("list_refs");
			const second = host.holdNextReply("list_refs");
			await sidebar.changes.complete("refs");
			await first.entered;

			await sidebar.changes.complete("refs");
			first.release(refsOf({ local: [makeBranch("older")] }));
			await second.entered;
			second.release(refsOf({ local: [makeBranch("latest")] }));

			expect(await screen.findByText("latest")).toBeInTheDocument();
			expect(screen.queryByText("older")).toBeNull();
		});

		it("says why they cannot be read", async () => {
			host.refusesNext("list_refs", {
				code: "io_error",
				message: "disk not ready",
			});

			Sidebar.show(host, { refs: {} });
			await repliesShown();

			expect(errorsShown()).toEqual(["disk not ready"]);
		});

		it("leaves a lost connection to the banner that names it", async () => {
			host.refusesNext("list_refs", NOT_CONNECTED);

			Sidebar.show(host, { refs: {} });
			await repliesShown();

			expect(host.count("list_refs")).toBe(1);
			expect(errorsShown()).toEqual([]);
		});

		it("keeps the refs it read last when they cannot be read again", async () => {
			const sidebar = Sidebar.show(host, { refs: { local: [main] } });
			await screen.findByText("main");
			host.refusesNext("list_refs", NOT_CONNECTED);

			await sidebar.changes.complete("refs");
			await repliesShown();

			expect(host.count("list_refs")).toBe(2);
			expect(screen.getByText("main")).toBeInTheDocument();
		});
	});

	describe("remote branches", () => {
		// A remote may be named after a key every JavaScript object already has.
		it.each(["my/fork", "__proto__", "constructor"])(
			"lists a branch of the remote %s under its whole name",
			async (remote) => {
				const sidebar = Sidebar.show(host, {
					refs: { remote: [makeRemoteBranch(remote, "topic")] },
				});

				await sidebar.pressSection("Remote (1)");

				expect(screen.getByTestId("remote-group-subheader")).toHaveTextContent(
					remote,
				);
				expect(screen.getByText("topic")).toBeInTheDocument();
			},
		);

		it("lists the remotes by name, numeric names by their value", async () => {
			const sidebar = Sidebar.show(host, {
				refs: {
					remote: [
						makeRemoteBranch("10", "topic"),
						makeRemoteBranch("origin", "main"),
						makeRemoteBranch("2", "topic"),
						makeRemoteBranch("backup", "main"),
					],
				},
			});

			await sidebar.pressSection("Remote (4)");

			expect(
				screen
					.getAllByTestId("remote-group-subheader")
					.map((header) => header.textContent?.trim()),
			).toEqual(["2", "10", "backup", "origin"]);
		});
	});

	describe("the filter", () => {
		const refs = {
			local: [main, login],
			remote: [makeRemoteBranch("origin", "topic")],
		};

		it("takes the focus on a slash", async () => {
			const sidebar = Sidebar.show(host, { refs });
			const section = await screen.findByRole("button", { name: "Remote (1)" });
			section.focus();

			await fireEvent.keyDown(section, { key: "/" });

			expect(sidebar.filter).toHaveFocus();
		});

		it("opens the section that holds a match, whatever the case typed", async () => {
			const sidebar = Sidebar.show(host, { refs });
			await screen.findByRole("button", { name: "Remote (1)" });

			await sidebar.search("TOPIC");

			expect(screen.getByRole("button", { name: "topic" })).toBeVisible();
		});

		it("folds that section again once Escape clears it", async () => {
			const sidebar = Sidebar.show(host, { refs });
			await screen.findByRole("button", { name: "Remote (1)" });
			await sidebar.search("topic");

			await fireEvent.keyDown(sidebar.filter, { key: "Escape" });

			expect(
				screen.getByRole("button", { name: "Remote (1)" }),
			).toBeInTheDocument();
			expect(screen.queryByRole("button", { name: "topic" })).toBeNull();
		});

		it("leaves a section folded by hand when the refs are read again", async () => {
			const sidebar = Sidebar.show(host, { refs });
			await screen.findByText("feature/login");
			await sidebar.search("login");
			await sidebar.pressSection("Local (1 of 2)");
			host.seedResponse(
				"list_refs",
				refsOf({ local: [main, login, makeBranch("fix/login")] }),
			);

			await sidebar.changes.complete("refs");

			expect(
				await screen.findByRole("button", { name: "Local (2 of 3)" }),
			).toBeInTheDocument();
			expect(screen.queryByText("fix/login")).not.toBeInTheDocument();
		});

		it("says when nothing matches", async () => {
			const sidebar = Sidebar.show(host, { refs });
			await screen.findByText("main");

			await sidebar.search("absent");

			expect(
				screen.getByRole("button", { name: "Local (0 of 2)" }),
			).toBeInTheDocument();
			expect(
				screen.getByText("No matching refs or stashes"),
			).toBeInTheDocument();
		});

		it("still offers a new branch when nothing matches", async () => {
			const sidebar = Sidebar.show(host, { refs });
			await screen.findByText("main");

			await sidebar.search("absent");

			expect(screen.getByLabelText("Create new branch")).toBeEnabled();
		});

		it("says nothing of the kind while a ref matches", async () => {
			const sidebar = Sidebar.show(host, { refs });
			await screen.findByText("main");

			await sidebar.search("main");

			expect(
				screen.getByRole("button", { name: "Local (1 of 2)" }),
			).toBeInTheDocument();
			expect(screen.queryByText("No matching refs or stashes")).toBeNull();
		});
	});

	describe("pressing a ref", () => {
		it.each([
			["local", "release", "refs/heads/release"],
			["tags", "release", "refs/tags/release"],
			["remote", "release", "refs/remotes/upstream/release"],
			["remote", "standalone", "refs/remotes/standalone"],
		])("goes to the %s ref displayed as %s", async (section, name, refName) => {
			const navigated: string[] = [];
			const sidebar = Sidebar.show(host, {
				refs: {
					local: [makeBranch("release"), makeBranch("upstream/release")],
					remote: [
						makeRemoteBranch("upstream", "release"),
						makeRemoteBranch(null, "standalone"),
					],
					tags: [
						makeRef({
							short_name: "release",
							name: "refs/tags/release",
							ref_type: "Tag",
						}),
					],
				},
				props: { onrefnavigate: (ref) => navigated.push(ref) },
			});
			await sidebar.pressSection("Remote (2)");
			await sidebar.pressSection("Tags (1)");
			const rows = within(screen.getByTestId(`branch-section-${section}`));

			await fireEvent.click(rows.getByRole("button", { name }));

			expect(navigated).toEqual([refName]);
		});
	});

	// jsdom lays nothing out, so these read the declared sizes off the class list.
	describe("a stash's row", () => {
		beforeEach(async () => {
			const sidebar = Sidebar.show(host, {
				refs: { stashes: [makeStash(0, { name: "On main: wip" })] },
			});
			await sidebar.pressSection("Stashes (1)");
		});

		it("gives its visibility toggle a 24x24 target", () => {
			expect(screen.getByLabelText("Hide wip")).toHaveClass(
				"min-w-target",
				"min-h-target",
			);
		});

		it("gives the toggle's room to the message while idle", () => {
			const toggle = screen.getByLabelText("Hide wip");

			expect(toggle.parentElement).toHaveClass("hidden", "group-hover:flex");
		});

		it("is as tall as every other row", () => {
			const row = screen.getByRole("button", { name: "wip" });

			expect(row.parentElement).toHaveClass("h-row");
		});

		it("says under the pointer what git's own list says of it", () => {
			expect(screen.getByRole("button", { name: "wip" })).toHaveAttribute(
				"data-tooltip",
				"stash@{0}: On main: wip",
			);
		});
	});
});

import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	buttonNamed,
	findButton,
} from "../../__tests__/helpers/button-named.js";
import { makeBranch } from "../../__tests__/helpers/factories.js";
import type { HeldReply } from "../../__tests__/helpers/next-replies.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { Sidebar } from "../../__tests__/helpers/sidebar/sidebar.js";
import { isStashing } from "../../lib/staging/stash-actions.js";
import BranchSidebar from "./BranchSidebar.svelte";

const refs = { local: [makeBranch("main", { is_head: true })] };

let host: RepositoryReadHost;
let sidebar: Sidebar;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	sidebar = Sidebar.show(host, { refs });
});

describe(BranchSidebar, () => {
	describe("creating a branch", () => {
		it("opens a folded Local on the branch's name", async () => {
			await sidebar.pressSection("Local (1)");

			await sidebar.press("Create new branch");

			expect(sidebar.newBranchName()).toHaveFocus();
			expect(screen.getByText("main")).toBeInTheDocument();
		});

		it("goes back to the open form with what it holds", async () => {
			const field = await sidebar.nameBranch("draft");
			const create = buttonNamed("Create new branch");
			create.focus();

			await fireEvent.click(create);

			expect(field).toHaveFocus();
			expect(field).toHaveValue("draft");
		});

		it("waits for a name", async () => {
			await sidebar.nameBranch("  ");

			expect(buttonNamed("Create")).toBeDisabled();
		});

		it("creates one however often its button is pressed", async () => {
			const created = host.holdNextReply("create_branch");
			const field = await sidebar.nameBranch("topic");
			await press("Create");

			await press("Create");

			expect(host.count("create_branch")).toBe(1);
			created.release();
			await repliesShown();
			expect(field).not.toBeInTheDocument();
		});

		it("says why a name is refused under it, until it is edited", async () => {
			const taken = "A branch named 'main' already exists";
			host.refuses("create_branch", { code: "branch_exists", message: taken });
			const field = await sidebar.nameBranch("main");

			await press("Create");
			await repliesShown();

			expect(field).toHaveAccessibleDescription(taken);
			expect(errorsShown()).toEqual([]);

			await fireEvent.input(field, { target: { value: "main-2" } });

			expect(field).toBeValid();
		});

		it("creates none on Escape", async () => {
			const field = await sidebar.nameBranch("draft");

			await fireEvent.keyDown(field, { key: "Escape" });

			expect(field).not.toBeInTheDocument();
			expect(host.count("create_branch")).toBe(0);
		});

		it("starts empty after Escape", async () => {
			const field = await sidebar.nameBranch("draft");
			await fireEvent.keyDown(field, { key: "Escape" });

			await sidebar.press("Create new branch");

			expect(sidebar.newBranchName()).toHaveFocus();
			expect(sidebar.newBranchName()).toHaveValue("");
		});
	});

	describe("creating a stash", () => {
		it("opens on the stash's name", async () => {
			await sidebar.press("Create new stash");

			expect(sidebar.newStashName()).toHaveFocus();
		});

		it("draws Stash as the small primary action", async () => {
			await sidebar.press("Create new stash");

			expect(await screen.findByRole("button", { name: "Stash" })).toHaveClass(
				"bg-accent",
				"h-control-sm",
			);
		});

		it("makes nothing on Escape", async () => {
			const field = await sidebar.nameStash("wip");

			await fireEvent.keyDown(field, { key: "Escape" });

			expect(field).not.toBeInTheDocument();
			expect(host.count("stash_save")).toBe(0);
		});

		it("says to stage first when nothing is staged", async () => {
			host.refuses("stash_save", {
				code: "nothing_to_stash",
				message: "Nothing to stash. Stage changes first.",
			});
			await sidebar.press("Create new stash");

			await press("Stash");

			expect(errorsShown()).toEqual(["Nothing to stash. Stage changes first."]);
		});

		describe("once it is asked for", () => {
			let field: HTMLElement;
			let save: HeldReply<"stash_save">;

			beforeEach(async () => {
				save = host.holdNextReply("stash_save");
				field = await sidebar.nameStash("wip");
				await press("Stash");
			});

			afterEach(async () => {
				save.release();
				await waitFor(() => expect(isStashing("/test/repo")).toBe(false));
			});

			it("saves it under the typed name", () => {
				expect(host.sent("stash_save")).toEqual([
					{ path: "/test/repo", message: "wip" },
				]);
			});

			it("holds the name still and keeps it readable", () => {
				expect(field).toHaveAttribute("readonly");
				expect(field).toBeEnabled();
			});

			it("shows the Stash button as busy rather than unavailable", async () => {
				const stash = await findButton("Stash");

				expect(stash).toHaveAttribute("aria-busy", "true");
				expect(stash).toBeEnabled();
			});
		});
	});
});

import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import { RepoViewFiles } from "../../__tests__/helpers/repo/repo-view-files.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewFiles;

beforeEach(() => {
	host = RepoViewFiles.untilTestEnds();
});

describe(RepoView, () => {
	describe("merge editor", () => {
		it("closes the active merge on Escape while another tab holds an anchored dialog", async () => {
			await host.openConflict("a.txt");
			const hiddenTab = document.createElement("div");
			hiddenTab.className = "invisible";
			const dialog = document.createElement("dialog");
			dialog.open = true;
			hiddenTab.append(dialog);
			document.body.append(hiddenTab);
			onTestFinished(() => hiddenTab.remove());
			const close = screen.getByRole("button", { name: "Close merge editor" });
			close.focus();

			await fireEvent.keyDown(close, { key: "Escape" });

			expect(
				screen.queryByRole("textbox", { name: "Merge output" }),
			).toBeNull();
		});

		it("leaves the merge editor open when Escape dismisses its Base dialog", async () => {
			host.seedResponse("get_merge_base", {
				scope: "conflict",
				text: "base text",
			});
			await host.openConflict("a.txt", {
				baseOid: anObjectId("base-oid"),
			});
			await fireEvent.click(
				screen.getByRole("button", { name: "Show merge base for conflict 1" }),
			);
			const dialog = await screen.findByRole("dialog");
			const close = within(dialog).getByRole("button", { name: "Close" });
			close.focus();

			expect(await fireEvent.keyDown(close, { key: "Escape" })).toBe(true);
			await fireEvent(dialog, new Event("cancel", { cancelable: true }));

			expect(screen.queryByRole("dialog")).toBeNull();
			expect(
				screen.getByRole("textbox", { name: "Merge output" }),
			).toBeVisible();
		});

		const takeOurs = { name: "Take conflict 1 from Current (Ours)" };

		it("keeps the picks in a conflicted file after its merge editor closes", async () => {
			await host.openConflict("a.txt", { paths: ["a.txt", "b.txt"] });
			await fireEvent.click(screen.getByRole("button", takeOurs));
			await fireEvent.click(
				screen.getByRole("button", { name: "Close merge editor" }),
			);
			expect(
				screen.queryByRole("button", { name: "Close merge editor" }),
			).toBeNull();

			await fireEvent.click(screen.getByText("a.txt"));

			expect(await screen.findByRole("button", takeOurs)).toHaveAttribute(
				"aria-pressed",
				"true",
			);
		});

		describe("when a conflict is resolved from its menu", () => {
			it("keeps the merge editor on the file it shows", async () => {
				await host.openConflict("b.txt", {
					paths: ["a.txt", "b.txt", "c.txt"],
				});

				await host.takeAllCurrent("a.txt", ["b.txt", "c.txt"]);

				expect(screen.getAllByText("b ours")).not.toHaveLength(0);
				expect(screen.queryByText("c ours")).toBeNull();
			});

			it("moves the merge editor on when the file it shows is resolved", async () => {
				await host.openConflict("b.txt", {
					paths: ["a.txt", "b.txt", "c.txt"],
				});

				await host.takeAllCurrent("b.txt", ["a.txt", "c.txt"]);

				expect(await screen.findAllByText("c ours")).not.toHaveLength(0);
			});

			it("keeps the takes made in the file it shows", async () => {
				await host.openConflict("b.txt", { paths: ["a.txt", "b.txt"] });
				await fireEvent.click(screen.getByRole("button", takeOurs));

				await host.takeAllCurrent("a.txt", ["b.txt"]);

				expect(screen.getByRole("button", takeOurs)).toHaveAttribute(
					"aria-pressed",
					"true",
				);
			});
		});
	});
});

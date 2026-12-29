import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	BrowsedMac,
	folders,
	home,
} from "../../__tests__/helpers/picker/browsed-mac.js";
import {
	folderToggle,
	keyIn,
	markedIn,
	optionNamed,
	pick,
	searchNamed,
	TOGGLE,
} from "../../__tests__/helpers/picker/shown-repository-picker.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { recordReveals } from "../../__tests__/helpers/reveal-recorder.js";
import { runOnPlatform } from "../../__tests__/helpers/run-on-platform.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import type { FolderThere } from "../../lib/command-replies.js";
import RecentReposPicker from "./RecentReposPicker.svelte";

const worktree = { name: "wt on m5p", path: "tailnet://m5p/Users/ada/.t3/wt" };

describe(RecentReposPicker, () => {
	describe("browsing a Mac's folders", () => {
		let host: RepositoryReadHost;
		let mac: BrowsedMac;

		beforeEach(() => {
			recordReveals();
			host = RepositoryReadHost.untilTestEnds();
			mac = new BrowsedMac(host);
		});

		it("starts at home, with its path in the field", async () => {
			await mac.browse();

			expect(mac.asked).toEqual(["~"]);
			expect(mac.field).toHaveValue("~/");
		});

		it("lists the folder a written path names, filtered by what follows its last slash", async () => {
			await mac.browse();

			await mac.write("~/.t3/w");

			expect(optionNamed(/^wt/)).toBeInTheDocument();
			expect(mac.asked).toEqual(["~", "~/.t3"]);
		});

		it("marks the letters the filter matches in each folder's name", async () => {
			await mac.browse();

			await mac.write("~/cd");

			expect(markedIn(/code/)).toEqual(["c", "d"]);
		});

		it("names a repository among the folders as one, for those who cannot see its icon", async () => {
			await mac.browse();

			await mac.write("~/.t3/");

			expect(optionNamed(/^wt Repository/)).toBeInTheDocument();
		});

		it("names no plain folder a repository", async () => {
			await mac.browse();

			expect(optionNamed(/code/)).not.toHaveTextContent("Repository");
		});

		it("names the keys the highlighted folder answers to", async () => {
			await mac.browse();

			const keys = screen.getByRole("list", { name: "Keyboard shortcuts" });
			expect(keys).toHaveTextContent("↵ Enter Folder");
			expect(keys).toHaveTextContent("⇥ Complete");
		});

		it("asks for a path where the field holds none", async () => {
			await mac.browse();

			await mac.write("");

			expect(
				screen.getByText("Type a path that starts with ~/ or /"),
			).toBeInTheDocument();
		});

		describe("going into a folder", () => {
			it("goes into the first one on Tab, putting its path in the field", async () => {
				await mac.browse();

				await mac.key("Tab");

				expect(mac.field).toHaveValue("~/code/");
				expect(screen.getByText("No folders here")).toBeInTheDocument();
			});

			it("goes into the highlighted one on Return", async () => {
				await mac.browse();

				await mac.key("Enter");

				expect(mac.field).toHaveValue("~/code/");
			});
		});

		describe("going up", () => {
			it("goes from the way up the arrow keys reach", async () => {
				await mac.browse();

				await mac.key("ArrowUp");
				await mac.key("Enter");

				expect(mac.field).toHaveValue("/Users/");
			});

			it("goes from a click on the way up", async () => {
				await mac.browse();
				await mac.key("Enter");

				await pick(/Up to the enclosing folder/);

				expect(mac.field).toHaveValue("~/");
			});

			it("goes when the slash after a folder is deleted", async () => {
				await mac.browse();
				await mac.key("Enter");

				await mac.write("~/code");

				expect(optionNamed(/code/)).toBeInTheDocument();
				expect(mac.asked).toEqual(["~", "~/code", "~"]);
			});

			it("goes back to the Mac on Backspace in an empty field, and stays open", async () => {
				const picker = await mac.browse();
				await mac.write("");

				await mac.key("Backspace");

				expect(searchNamed("Search m5p")).toBeInTheDocument();
				expect(picker.closes).toBe(0);
			});
		});

		describe("opening a repository", () => {
			it("completes its name on Tab without opening it", async () => {
				const picker = await mac.browse();
				await mac.write("~/.t3/w");

				await mac.key("Tab");

				expect(mac.field).toHaveValue("~/.t3/wt");
				expect(picker.picked).toEqual([]);
			});

			it("opens the completed name on Return", async () => {
				const picker = await mac.browse();
				await mac.write("~/.t3/w");
				await mac.key("Tab");

				await mac.key("Enter");

				expect(picker.picked).toEqual([worktree]);
			});

			it("opens one in a hidden folder that Trunk there never opened", async () => {
				const picker = await mac.browse();
				await mac.key(">", { metaKey: true, shiftKey: true });
				await pick(/\.t3/);

				await pick(/wt/);

				expect(picker.picked).toEqual([worktree]);
			});
		});

		describe("the hidden folders", () => {
			it("are left out", async () => {
				await mac.browse();

				expect(screen.queryByRole("option", { name: /\.t3/ })).toBeNull();
			});

			it("show once the filter starts with a dot", async () => {
				await mac.browse();

				await mac.write("~/.");

				expect(optionNamed(/\.t3/)).toBeInTheDocument();
			});

			it("show while their toggle is pressed", async () => {
				await mac.browse();

				await press(TOGGLE);

				expect(folderToggle()).toHaveAttribute("aria-pressed", "true");
				expect(optionNamed(/\.t3/)).toBeInTheDocument();
			});

			it("are saved as the user's choice", async () => {
				await mac.browse();

				await press(TOGGLE);

				expect(host.preferences.get("picker_hidden_folders")).toBe(true);
			});

			it("show from the start where the user last showed them", async () => {
				host.preferences.set("picker_hidden_folders", true);
				await mac.settings.load();

				await mac.browse();

				expect(optionNamed(/\.t3/)).toBeInTheDocument();
			});

			it("still show when the picker opens again", async () => {
				const picker = await mac.browse();
				await press(TOGGLE);
				picker.remove();

				await mac.browse();

				expect(optionNamed(/\.t3/)).toBeInTheDocument();
			});

			it("say so when the choice cannot be saved", async () => {
				host.refuses("prefs_set", { code: "io_error", message: "disk full" });
				await mac.browse();

				await press(TOGGLE);

				expect(errorsShown()).toEqual([
					"Could not save the hidden folders setting: disk full",
				]);
			});

			it.each([
				["MacIntel", "Meta+Shift+Period"],
				["Win32", "Control+Shift+Period"],
			])(
				"tell assistive tech the shortcut that shows them on %s",
				async (platform, shortcut) => {
					runOnPlatform(platform);

					await mac.browse();

					expect(folderToggle()).toHaveAttribute("aria-keyshortcuts", shortcut);
				},
			);

			it.each([
				["MacIntel", { metaKey: true }],
				["Win32", { ctrlKey: true }],
			])("show on the shortcut %s has for them", async (platform, held) => {
				runOnPlatform(platform);
				await mac.browse();

				await mac.key(">", { shiftKey: true, ...held });

				expect(optionNamed(/\.t3/)).toBeInTheDocument();
			});
		});

		describe("when a folder cannot be listed", () => {
			it("says why", async () => {
				await mac.browse();

				await mac.write("/gone/");

				expect(screen.getByRole("status")).toHaveTextContent(
					"/gone does not exist",
				);
				expect(screen.queryByText("No matches")).toBeNull();
			});

			it("stops saying why once the field names no folder", async () => {
				await mac.browse();
				await mac.write("/gone/");

				await mac.write("");

				expect(screen.getByRole("status")).not.toHaveTextContent(
					"/gone does not exist",
				);
			});

			it("offers to reconnect to a Mac it lost, once the user goes back to it", async () => {
				mac.answerFolders({ ...folders, "/gone": { kind: "not_connected" } });
				await mac.browse();
				await mac.write("/gone/");
				await mac.write("");

				await mac.key("Backspace");
				await keyIn("Search m5p", "Backspace");

				expect(optionNamed(/m5p.*Not connected/)).toBeInTheDocument();
			});
		});

		describe("while a Mac lists the next folder", () => {
			let next: PromiseWithResolvers<FolderThere>;
			beforeEach(async () => {
				next = Promise.withResolvers<FolderThere>();
				mac.answerFolders({ ...folders, "~/code": next.promise });
				await mac.browse();
				await mac.key("Enter");
			});

			it("keeps the last folder's rows, with the same one highlighted", () => {
				expect(optionNamed(/code/)).toHaveAttribute("aria-selected", "true");
				expect(screen.getByRole("listbox")).toHaveAttribute(
					"aria-busy",
					"true",
				);
			});

			it("keeps naming the keys of the highlighted row", () => {
				expect(
					screen.getByRole("list", { name: "Keyboard shortcuts" }),
				).toHaveTextContent("↵ Enter Folder");
			});

			it("says it is listing", () => {
				expect(screen.getByText("Listing folders…")).toBeInTheDocument();
			});

			it("goes nowhere from the rows that are about to go", async () => {
				await mac.key("Enter");
				await mac.key("Tab");
				await pick(/Up to the enclosing folder/);

				expect(mac.field).toHaveValue("~/code/");
				expect(mac.asked).toEqual(["~", "~/code"]);
			});

			it("shows the next one's rows once it answers", async () => {
				next.resolve(folders["~/.t3"] as FolderThere);
				await repliesShown();

				expect(optionNamed(/^wt/)).toHaveAttribute("aria-selected", "true");
				expect(screen.queryByRole("option", { name: /code/ })).toBeNull();
				expect(screen.queryByText("Listing folders…")).toBeNull();
			});

			it("stays in the last one when the user went back before the answer", async () => {
				await mac.write("~/");

				next.resolve(folders["~/.t3"] as FolderThere);
				await repliesShown();

				expect(optionNamed(/code/)).toBeInTheDocument();
				expect(screen.queryByText("Listing folders…")).toBeNull();
			});

			it("does not say that nothing matches after a folder with no rows", async () => {
				await mac.write("/gone/");

				await mac.write("~/code/");

				expect(screen.queryByText("No matches")).toBeNull();
			});
		});

		describe("when a folder answers after the user went on", () => {
			it("still learns from home how to write its paths", async () => {
				const late = Promise.withResolvers<FolderThere>();
				mac.answerFolders({
					...folders,
					"~": late.promise,
					"/Users/ada": home,
				});
				await mac.browse();
				await mac.write("/Users/ada/");
				late.resolve(home);
				await repliesShown();

				await mac.key("Enter");

				expect(mac.field).toHaveValue("~/code/");
			});

			it("keeps the folder they went on to", async () => {
				const late = Promise.withResolvers<FolderThere>();
				mac.answerFolders({ ...folders, "~/code": late.promise });
				await mac.browse();
				await mac.key("Enter");
				await mac.write("~/code/trunk/");

				late.resolve(folders["~/.t3"]);
				await repliesShown();

				expect(optionNamed("Open trunk on m5p")).toBeInTheDocument();
				expect(screen.queryByRole("option", { name: /wt/ })).toBeNull();
			});
		});
	});
});

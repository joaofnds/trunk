import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { reportSizes } from "../../__tests__/helpers/fake-resize-observer.js";
import { droppedFolders } from "../../__tests__/helpers/files/shown-path-label.js";
import {
	keyIn,
	markedIn,
	optionNames,
	pick,
	RECENT_SEARCH,
	ShownPicker,
	searchFor,
	searchNamed,
	twoRecent,
} from "../../__tests__/helpers/picker/shown-repository-picker.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { stubTextWidth } from "../../__tests__/helpers/text-canvas.js";
import RecentReposPicker from "./RecentReposPicker.svelte";

describe(RecentReposPicker, () => {
	let host: RepositoryReadHost;

	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("opens as a modal named for assistive tech", async () => {
		await ShownPicker.show();

		expect(
			screen.getByRole("dialog", { name: "Open a Recent Repository" }),
		).toHaveAttribute("open");
	});

	it("asks for a folder choice at Open Repository", async () => {
		const picker = await ShownPicker.show();

		await press("Open Repository");

		expect(picker.picked).toEqual(["choose"]);
	});

	it("closes when the dialog is cancelled", async () => {
		const picker = await ShownPicker.show();

		await fireEvent(screen.getByRole("dialog"), new Event("cancel"));

		expect(picker.closes).toBe(1);
	});

	describe("when nothing is recent", () => {
		it("offers Open Repository as the primary action", async () => {
			await ShownPicker.show();

			expect(
				screen.getByRole("button", { name: "Open Repository" }),
			).toHaveClass("bg-accent");
		});
	});

	describe("when the recent repositories cannot be read", () => {
		beforeEach(async () => {
			host.refuses("prefs_get", {
				code: "io_error",
				message: "disk not ready",
			});

			await ShownPicker.show();
		});

		it("says why", () => {
			expect(errorsShown()).toEqual(["disk not ready"]);
		});

		it("offers Open Repository as the primary action", () => {
			expect(
				screen.getByRole("button", { name: "Open Repository" }),
			).toHaveClass("bg-accent");
		});
	});

	describe("the recent repositories", () => {
		beforeEach(() => host.preferences.set("recent_repos", twoRecent));

		it("are named to assistive tech as the arrow keys reach them", async () => {
			await ShownPicker.show();
			const field = searchNamed(RECENT_SEARCH);

			await fireEvent.keyDown(field, { key: "ArrowDown" });

			const reached = screen.getByRole("option", { selected: true });
			expect(field).toHaveAttribute("aria-activedescendant", reached.id);
			expect(field).toHaveAttribute(
				"aria-controls",
				screen.getByRole("listbox").id,
			);
		});

		it("are options, in the order they were opened", async () => {
			await ShownPicker.show();

			expect(optionNames()).toEqual(["trunk", "dotfiles"]);
		});

		it("load with the focus in their search field", async () => {
			await ShownPicker.show();

			expect(searchNamed(RECENT_SEARCH)).toHaveFocus();
		});

		it("are picked with a click", async () => {
			const picker = await ShownPicker.show();

			await pick(/dotfiles/);

			expect(picker.picked).toEqual([twoRecent[1]]);
		});

		it("start again at the best match as the search changes", async () => {
			const picker = await ShownPicker.show();
			await keyIn(RECENT_SEARCH, "ArrowDown");

			await searchFor(RECENT_SEARCH, "t");
			await keyIn(RECENT_SEARCH, "Enter");

			expect(optionNames()).toEqual(["trunk", "dotfiles"]);
			expect(picker.picked).toEqual([twoRecent[0]]);
		});

		it("are shown from the top as the search changes", async () => {
			await ShownPicker.show();
			const list = screen.getByRole("listbox");
			list.scrollTop = 40;

			await searchFor(RECENT_SEARCH, "t");

			expect(list.scrollTop).toBe(0);
		});

		it("are found by the letters of their folders and name, as fzf does", async () => {
			const lms = { name: "api", path: "/Users/test/code/livefire/lms/api" };
			host.preferences.set("recent_repos", [...twoRecent, lms]);
			await ShownPicker.show();

			await searchFor(RECENT_SEARCH, "livefire api");

			expect(optionNames()).toEqual(["api"]);
		});

		it("say aloud when none match the search", async () => {
			await ShownPicker.show();
			const region = screen.getByRole("status");

			await searchFor(RECENT_SEARCH, "zzz");

			expect(screen.getByRole("status")).toBe(region);
			expect(region).toHaveTextContent("No matches");
		});

		it("leave out the first folders of a path too long for the list", async () => {
			const sizes = reportSizes(() => ({
				width: stubTextWidth("…/code/dotfiles"),
				height: 0,
			}));
			await ShownPicker.show();

			sizes.report();
			await tick();

			expect(droppedFolders()).toEqual(["/Users/test/", "/Users/test/"]);
		});

		it("mark the letters the search matches in their name and path", async () => {
			await ShownPicker.show();

			await searchFor(RECENT_SEARCH, "trk");

			expect(markedIn(/trunk/)).toEqual(["tr", "k", "tr", "k"]);
		});

		it.each([
			["composing", { isComposing: true }],
			["ending a composition, as WebKit reports it", { keyCode: 229 }],
		])("leave Enter to an input method that is %s", async (_, state) => {
			const picker = await ShownPicker.show();

			await keyIn(RECENT_SEARCH, "Enter", state);

			expect(picker.picked).toEqual([]);
		});
	});
});

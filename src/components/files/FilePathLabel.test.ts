import { render, screen, within } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import {
	droppedFolders,
	shortenedNames,
	showFullPath,
	showLabelWithRoom,
} from "../../__tests__/helpers/files/shown-path-label.js";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { textOf } from "../../__tests__/helpers/shown-text.js";
import { stubTextWidth } from "../../__tests__/helpers/text-canvas.js";
import { layOutText } from "../../__tests__/helpers/text-layout.js";
import FilePathLabel from "./FilePathLabel.svelte";

describe(FilePathLabel, () => {
	describe("in Full Path", () => {
		it("mutes the folders of a full path and sets its file name in bold", () => {
			showFullPath({ path: "src/lib/main.ts" });

			expect(
				getByTooltip(document.body, "src/lib/main.ts").textContent?.trim(),
			).toBe("src/lib/main.ts");
			expect(screen.getByText("src/lib/")).toHaveClass("text-text-muted");
			expect(screen.getByText("main.ts")).toHaveClass("font-semibold");
		});

		it("keeps a full path's file name at its weight while a filter marks it", () => {
			const view = showFullPath({
				path: "src/main.ts",
				match: { path: [4, 5], oldPath: [] },
			});

			expect(view.container.querySelector("span.font-semibold")).toBeNull();
			expect(
				getByTooltip(document.body, "src/main.ts").textContent?.trim(),
			).toBe("src/main.ts");
		});

		it("prints a file at the root without a folder", () => {
			showFullPath({ path: "main.ts" });

			expect(getByTooltip(document.body, "main.ts").textContent?.trim()).toBe(
				"main.ts",
			);
			expect(screen.getByText("main.ts")).toHaveClass("font-semibold");
		});
	});

	describe("in a narrow row", () => {
		const PATH = "src/lib/ui/Row.svelte";
		const FOLDER = "src/lib/ui";

		it("shows the whole folder while it fits", () => {
			showLabelWithRoom(stubTextWidth(FOLDER), { path: PATH });

			expect(droppedFolders()).toEqual([]);
			expect(screen.getByTestId("path-directory")).toHaveTextContent(FOLDER);
		});

		it("leaves out whole folders from the start of one that does not fit", () => {
			showLabelWithRoom(stubTextWidth(FOLDER) - 1, { path: PATH });

			expect(droppedFolders()).toEqual(["src/"]);
			expect(screen.getByTestId("path-directory")).toHaveTextContent(
				/…\/lib\/ui$/,
			);
		});

		it("shares the room between both folders of a file that moved", () => {
			showLabelWithRoom(stubTextWidth("…/ui/→src/") + 8, {
				path: "src/Row.svelte",
				oldPath: PATH,
			});

			expect(droppedFolders()).toEqual(["src/lib/"]);
		});

		it("gives the word before the folder a file in a tree came from its own room", () => {
			showLabelWithRoom(stubTextWidth("from…/ui/") + 4, {
				path: "src/Row.svelte",
				oldPath: PATH,
				tree: true,
			});

			expect(droppedFolders()).toEqual(["src/lib/"]);
		});

		it("keeps the letters a filter matched in their place", () => {
			showLabelWithRoom(stubTextWidth("…/ui"), {
				path: PATH,
				match: { path: [8], oldPath: [] },
			});

			expect(
				within(screen.getByTestId("path-directory")).getByText("u").tagName,
			).toBe("MARK");
		});

		it("leaves folders out of a full path before any letter of its name", () => {
			showLabelWithRoom(
				stubTextWidth("…/Row.svelte"),
				{ path: PATH },
				"full-path",
			);

			expect(droppedFolders()).toEqual([`${FOLDER}/`]);
			expect(screen.getByText("Row.svelte")).toBeInTheDocument();
		});

		it("shares the room between both full paths of a rename", () => {
			showLabelWithRoom(
				stubTextWidth("…/ui/Row.svelte→src/Row.svelte") + 8,
				{ path: "src/Row.svelte", oldPath: PATH },
				"full-path",
			);

			expect(droppedFolders()).toEqual(["src/lib/"]);
		});
	});

	describe("with too little room for a name", () => {
		const PATH = "src/Breadcrumb.svelte";
		const OLD_PATH = "src/BreadcrumbTrail.svelte";
		const ROOM = stubTextWidth("Bre…elte");

		it.each(["filename-first", "full-path"] as const)(
			"cuts the name in its middle in the %s style",
			(style) => {
				showLabelWithRoom(ROOM, { path: "Breadcrumb.svelte" }, style);

				expect(shortenedNames()).toEqual(["Bre…elte"]);
			},
		);

		it("keeps the whole name in the page", () => {
			showLabelWithRoom(ROOM, { path: PATH });

			expect(screen.getByText("Breadcrumb.svelte")).toBeInTheDocument();
		});

		it("shares the room between both names of a rename", () => {
			showLabelWithRoom(2 * ROOM + stubTextWidth("→") + 8, {
				path: PATH,
				oldPath: OLD_PATH,
			});

			expect(shortenedNames()).toEqual(["Bre…elte", "Bre…elte"]);
		});

		it("shares the room between both names of a rename shown with its folders", () => {
			showLabelWithRoom(
				2 * (stubTextWidth("…/") + ROOM) + stubTextWidth("→") + 8,
				{ path: PATH, oldPath: OLD_PATH },
				"full-path",
			);

			expect(shortenedNames()).toEqual(["Bre…elte", "Bre…elte"]);
			expect(droppedFolders()).toEqual(["src/", "src/"]);
		});

		it("keeps the letters a filter matched in their place on both sides of the cut", () => {
			showLabelWithRoom(ROOM, {
				path: PATH,
				match: { path: [4, 20], oldPath: [] },
			});

			expect(screen.getAllByRole("mark", { hidden: true }).map(textOf)).toEqual(
				["B", "e"],
			);
		});
	});

	describe("its tooltip", () => {
		it("is left out while the label shows the whole path", () => {
			render(FilePathLabel, { path: "src/lib/main.ts" });
			const label = getByTooltip(document.body, "src/lib/main.ts");
			layOutText(label, 100, 200);

			expect(tooltipOver(label)).toBeNull();
		});

		it("spells out the path of a file in a tree, whose name leaves its folders to the rows above", () => {
			render(FilePathLabel, { path: "src/lib/main.ts", tree: true });
			const label = getByTooltip(document.body, "src/lib/main.ts");
			layOutText(label, 100, 200);

			expect(tooltipOver(label)).toBe("src/lib/main.ts");
		});
	});
});

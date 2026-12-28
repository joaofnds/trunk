import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { showFullPath } from "../../__tests__/helpers/files/shown-path-label.js";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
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

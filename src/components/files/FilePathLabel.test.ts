import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { FILE_LABEL_STYLE } from "../../lib/files/file-label-style.svelte.js";
import FilePathLabel from "./FilePathLabel.svelte";

function renderFullPath(props: {
	path: string;
	match?: { path: readonly number[]; oldPath: readonly number[] };
}) {
	return render(FilePathLabel, {
		context: new Map([[FILE_LABEL_STYLE, { current: "full-path" }]]),
		props,
	});
}

describe("FilePathLabel in Full Path", () => {
	it("mutes the folders of a full path and sets its file name in bold", () => {
		renderFullPath({ path: "src/lib/main.ts" });

		expect(
			getByTooltip(document.body, "src/lib/main.ts").textContent?.trim(),
		).toBe("src/lib/main.ts");
		expect(screen.getByText("src/lib/")).toHaveClass("text-text-muted");
		expect(screen.getByText("main.ts")).toHaveClass("font-semibold");
	});

	it("keeps a full path's file name at its weight while a filter marks it", () => {
		const view = renderFullPath({
			path: "src/main.ts",
			match: { path: [4, 5], oldPath: [] },
		});

		expect(view.container.querySelector("span.font-semibold")).toBeNull();
		expect(getByTooltip(document.body, "src/main.ts").textContent?.trim()).toBe(
			"src/main.ts",
		);
	});

	it("prints a file at the root without a folder", () => {
		renderFullPath({ path: "main.ts" });

		expect(getByTooltip(document.body, "main.ts").textContent?.trim()).toBe(
			"main.ts",
		);
		expect(screen.getByText("main.ts")).toHaveClass("font-semibold");
	});
});

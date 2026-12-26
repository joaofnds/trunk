import { screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { BINARY_ROW } from "../../__tests__/helpers/diff-parts.js";
import { binaryFile } from "../../__tests__/helpers/diff-row-fixture.js";
import { showDiffViewer } from "../../__tests__/helpers/diff-viewer.js";
import type { FileDiff } from "../../lib/command-replies.js";
import { sidesOf } from "../../lib/files/diff-sides.js";
import DiffViewer from "./DiffViewer.svelte";

const logo: FileDiff = { ...binaryFile(), old_size: 1200, new_size: 3400 };

function imagesShown(): Record<string, string | null> {
	const images = screen.queryAllByRole("img");
	return Object.fromEntries(
		images.map((img) => [img.getAttribute("alt"), img.getAttribute("src")]),
	);
}

describe(DiffViewer, () => {
	describe("on a binary image", () => {
		it("shows a commit's image at its parent and at the commit", async () => {
			await showDiffViewer({
				diffKind: "commit",
				sides: {
					before: { type: "commit", oid: "aaa" },
					after: { type: "commit", oid: "bbb" },
				},
				file: logo,
			});

			expect(imagesShown()).toEqual({
				Before:
					"trunk-asset://asset/?repo=%2Frepo&rev=commit-aaa&path=assets%2Flogo.png",
				After:
					"trunk-asset://asset/?repo=%2Frepo&rev=commit-bbb&path=assets%2Flogo.png",
			});
		});

		it.each([
			{ diffKind: "staged", before: "head", after: "index" },
			{ diffKind: "unstaged", before: "index", after: "working-tree" },
		] as const)(
			"shows a $diffKind image on the two sides it compares",
			async ({ diffKind, before, after }) => {
				await showDiffViewer({
					diffKind,
					sides: sidesOf({ kind: diffKind, commit: null }),
					file: logo,
					refreshToken: 2,
				});

				expect(imagesShown()).toEqual({
					Before: `trunk-asset://asset/?repo=%2Frepo&rev=${before}&path=assets%2Flogo.png&v=2`,
					After: `trunk-asset://asset/?repo=%2Frepo&rev=${after}&path=assets%2Flogo.png&v=2`,
				});
			},
		);

		it("shows an opened image once, as it is on disk, with its size", async () => {
			await showDiffViewer({
				diffKind: "current_file",
				file: { ...logo, status: null, old_size: null },
			});

			expect(Object.keys(imagesShown())).toEqual(["Current"]);
			expect(
				screen.getByRole("figure", { name: /^Current/ }),
			).toHaveTextContent("3.4 KB");
		});
	});

	it("shows the sizes of a binary file that is not an image", async () => {
		const { container } = await showDiffViewer({
			file: { ...logo, path: "assets/font.woff2" },
		});

		expect(container.querySelector(BINARY_ROW)).toHaveTextContent(
			"Binary file, 1.2 KB → 3.4 KB",
		);
		expect(imagesShown()).toEqual({});
	});
});

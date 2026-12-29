import { fireEvent, render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	anImage,
	imageFigure,
	showImageDiff,
} from "../../__tests__/helpers/diff/shown-image-diff.js";
import { anObjectId } from "../../__tests__/helpers/object-ids.js";
import ImageDiff from "./ImageDiff.svelte";

describe(ImageDiff, () => {
	it("shows the image before and after the change, with each side's size", () => {
		showImageDiff(anImage());

		expect(screen.getByRole("img", { name: "Before" })).toHaveAttribute(
			"src",
			"trunk-asset://asset/?repo=%2Fr&rev=commit-aaa&path=assets%2Flogo.png",
		);
		expect(screen.getByRole("img", { name: "After" })).toHaveAttribute(
			"src",
			"trunk-asset://asset/?repo=%2Fr&rev=commit-bbb&path=assets%2Flogo.png",
		);
		expect(imageFigure("Before")).toHaveTextContent("1.2 KB");
		expect(imageFigure("After")).toHaveTextContent("3.4 KB");
	});

	it("names each side's pixel size once the image has loaded", async () => {
		showImageDiff(anImage());
		const after = screen.getByRole("img", { name: "After" });
		Object.defineProperty(after, "naturalWidth", { value: 64 });
		Object.defineProperty(after, "naturalHeight", { value: 32 });

		await fireEvent.load(after);

		expect(imageFigure("After")).toHaveTextContent("64 × 32 pixels, 3.4 KB");
	});

	it("reads a renamed image's before side at its old path", () => {
		showImageDiff(anImage({ status: "Renamed", old_path: "img/old.png" }));

		expect(screen.getByRole("img", { name: "Before" })).toHaveAttribute(
			"src",
			"trunk-asset://asset/?repo=%2Fr&rev=commit-aaa&path=img%2Fold.png",
		);
	});

	it("asks for the file on disk again after each refresh", () => {
		showImageDiff(anImage(), { type: "workingTree" });

		expect(screen.getByRole("img", { name: "After" })).toHaveAttribute(
			"src",
			"trunk-asset://asset/?repo=%2Fr&rev=working-tree&path=assets%2Flogo.png&v=4",
		);
	});

	it("names the content in the address of a side that moves, so a staged picture is never the cached one", () => {
		render(ImageDiff, {
			props: {
				repoPath: "/r",
				file: anImage({
					old_id: anObjectId("c0ffee"),
					new_id: anObjectId("f00d"),
				}),
				before: { type: "head" },
				after: { type: "index" },
				version: 4,
			},
		});

		expect(screen.getByRole("img", { name: "Before" })).toHaveAttribute(
			"src",
			"trunk-asset://asset/?repo=%2Fr&rev=head&path=assets%2Flogo.png&v=c0ffee",
		);
		expect(screen.getByRole("img", { name: "After" })).toHaveAttribute(
			"src",
			"trunk-asset://asset/?repo=%2Fr&rev=index&path=assets%2Flogo.png&v=f00d",
		);
	});

	describe("when the change added or deleted the image", () => {
		it.each([
			["New", "After"],
			["Deleted", "Before"],
		] as const)(
			"shows a file the change %s on one side alone",
			(status, side) => {
				showImageDiff(anImage({ status }));

				expect(
					screen.getAllByRole("img").map((image) => image.getAttribute("alt")),
				).toEqual([side]);
			},
		);
	});

	describe("when the webview cannot draw the image", () => {
		it("says so and still names its size", async () => {
			showImageDiff(anImage());

			await fireEvent.error(screen.getByRole("img", { name: "After" }));

			expect(imageFigure("After")).toHaveTextContent(
				"Could not preview this image",
			);
			expect(imageFigure("After")).toHaveTextContent("3.4 KB");
		});

		it("draws the image again once the file changes", async () => {
			const view = showImageDiff(anImage(), { type: "workingTree" });
			await fireEvent.error(screen.getByRole("img", { name: "After" }));

			await view.rerender({ version: 5 });

			expect(screen.getByRole("img", { name: "After" })).toBeVisible();
			expect(imageFigure("After")).not.toHaveTextContent(
				"Could not preview this image",
			);
		});
	});
});

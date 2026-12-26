import { describe, expect, it } from "vitest";
import {
	sourceOf,
	stylesheets,
} from "./__tests__/helpers/markup-guards/source-files.js";

describe("app.css", () => {
	it("imports every other stylesheet", () => {
		const imported = Array.from(
			sourceOf("app.css").matchAll(/^@import "\.\/(.+)";$/gm),
			([, path]) => path,
		);

		expect(imported.toSorted()).toEqual(
			stylesheets.filter((file) => file !== "app.css").toSorted(),
		);
	});
});

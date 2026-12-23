import { describe, expect, it } from "vitest";
import { savedOption } from "./saved-values.js";

describe("savedOption", () => {
	it("is the saved value when it is one of the options", () => {
		expect(savedOption("split", ["inline", "split"])).toBe("split");
	});

	it.each(["sideways", null, 1])("is nothing for %s", (saved) => {
		expect(savedOption(saved, ["inline", "split"])).toBeUndefined();
	});
});

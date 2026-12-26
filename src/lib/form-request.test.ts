import { describe, expect, it } from "vitest";
import { typedInto } from "./form-request.js";

describe("typedInto", () => {
	it("reads what was typed into a field", () => {
		expect(typedInto({ name: "topic" }, "name")).toBe("topic");
	});

	it("reads a field left empty", () => {
		expect(typedInto({ message: "" }, "message")).toBe("");
	});

	it("refuses a field the form does not have", () => {
		expect(() => typedInto({ name: "topic" }, "message")).toThrow(
			"the form has no field message",
		);
	});
});

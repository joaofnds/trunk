import { describe, expect, it } from "vitest";
import { initials } from "./initials.js";
import CASES from "./initials-cases.json";

describe("initials", () => {
	it.each(CASES)("derives $initials from $name", (person) => {
		expect(initials(person.name)).toBe(person.initials);
	});
});

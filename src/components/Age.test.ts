import { describe, expect, it } from "vitest";
import { tooltipOver } from "../__tests__/helpers/hovered-tooltip.js";
import { showTwoHoursOld } from "../__tests__/helpers/shown-age.js";
import { exactLabel } from "../lib/relative-time.js";
import Age from "./Age.svelte";

describe(Age, () => {
	it("says how long ago it was", () => {
		expect(showTwoHoursOld().age).toHaveTextContent(/^2h ago$/);
	});

	it("leaves out the ago where the line has no room for it", () => {
		expect(showTwoHoursOld({ omitsAgo: true }).age).toHaveTextContent(/^2h$/);
	});

	it("gives the exact date to a pointer and to a screen reader", () => {
		const { at, age } = showTwoHoursOld();

		expect(age).toHaveAccessibleName(exactLabel(at));
		expect(tooltipOver(age)).toBe(exactLabel(at));
	});
});

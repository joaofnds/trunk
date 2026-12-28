import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { shortenedNames } from "../__tests__/helpers/files/shown-path-label.js";
import { showWithRoom } from "../__tests__/helpers/shown-with-room.js";
import { stubTextWidth } from "../__tests__/helpers/text-canvas.js";
import type { TextFont } from "../lib/text-measure.js";
import RefName from "./RefName.svelte";

const FONT: TextFont = { family: "sans", weight: "regular", step: "callout" };
const NAME = "fix/retry-after-reset";

describe(RefName, () => {
	it("shows the whole name while it fits", () => {
		showWithRoom(stubTextWidth(NAME), () =>
			render(RefName, { props: { name: NAME, font: FONT } }),
		);

		expect(screen.getByText(NAME)).toBeInTheDocument();
		expect(shortenedNames()).toEqual([]);
	});

	describe("when the name does not fit", () => {
		it("keeps its start and its end", () => {
			showWithRoom(stubTextWidth("fix/re…-reset"), () =>
				render(RefName, { props: { name: NAME, font: FONT } }),
			);

			expect(shortenedNames()).toEqual(["fix/re…-reset"]);
		});

		it("leaves the whole name to a screen reader", () => {
			showWithRoom(stubTextWidth("fix/re…-reset"), () =>
				render(RefName, { props: { name: NAME, font: FONT } }),
			);

			expect(screen.getByText(NAME)).toHaveClass("sr-only");
		});
	});
});

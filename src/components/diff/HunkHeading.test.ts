import { render, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { layOutText } from "../../__tests__/helpers/text-layout.js";
import HunkHeading from "./HunkHeading.svelte";

describe(HunkHeading, () => {
	const header = "@@ -1,3 +1,3 @@ fn open_repository(path: &Path)";

	it("reads whole in a tooltip while its bar cuts it", () => {
		render(HunkHeading, { props: { header, index: 0, context: undefined } });
		const heading = screen.getByTestId("hunk-range");
		layOutText(heading, 400, 150);

		expect(tooltipOver(heading)).toBe(header);
	});

	it("has no tooltip while it fits", () => {
		render(HunkHeading, { props: { header, index: 0, context: undefined } });
		const heading = screen.getByTestId("hunk-range");
		layOutText(heading, 150, 150);

		expect(tooltipOver(heading)).toBeNull();
	});
});

import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { showUncommittedRow } from "../../__tests__/helpers/graph/shown-uncommitted-row.js";
import UncommittedRow from "./UncommittedRow.svelte";

describe(UncommittedRow, () => {
	it("is selected by a click on it", async () => {
		const asked = showUncommittedRow();

		await fireEvent.click(screen.getByRole("option"));

		expect(asked).toEqual(["select"]);
	});

	it("asks for the draft's summary on a click on the message, in place of being selected", async () => {
		const asked = showUncommittedRow();

		await fireEvent.click(
			screen.getByRole("button", { name: /edit commit summary/ }),
		);

		expect(asked).toEqual(["edit the draft"]);
	});

	it("lets the message's pencil show under the pointer anywhere on the row", () => {
		showUncommittedRow();
		expect(screen.getByRole("option")).toHaveClass("group");
	});

	it("counts the comments on it", () => {
		showUncommittedRow({ commentTally: { open: 2 } });

		expect(
			screen.getByRole("img", { name: "2 open review comments" }),
		).toBeVisible();
	});

	it("steps back while a search finds other rows", () => {
		showUncommittedRow({ passedBySearch: true });
		expect(screen.getByRole("option")).toHaveClass("search-dim");
	});
});

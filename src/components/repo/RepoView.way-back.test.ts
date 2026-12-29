import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { pressKey } from "../../__tests__/helpers/repo/repo-view-selection.js";
import { placeOn } from "../../__tests__/helpers/repo/shown-place.js";
import { WanderingReader } from "../../__tests__/helpers/repo/wandering-reader.js";
import RepoView from "./RepoView.svelte";

let reader: WanderingReader;

beforeEach(async () => {
	reader = await WanderingReader.start();
});

describe(RepoView, () => {
	describe("going back from a commit's parent", () => {
		beforeEach(async () => {
			await reader.select("first");
			await reader.followParent("second");
		});

		it("returns to the commit whose link was followed", async () => {
			await reader.go("back");

			expect(reader.on).toEqual(placeOn("first"));
		});

		it("retraces each link, the last one first", async () => {
			await reader.followParent("third");
			await reader.go("back");
			const once = reader.on;

			await reader.go("back");

			expect(once).toEqual(placeOn("second"));
			expect(reader.on).toEqual(placeOn("first"));
		});

		it("goes to the parent again on forward", async () => {
			await reader.go("back");

			await reader.go("forward");

			expect(reader.on).toEqual(placeOn("second"));
		});

		it("leaves the way back open after going forward", async () => {
			await reader.go("back");
			await reader.go("forward");

			await reader.go("back");

			expect(reader.on).toEqual(placeOn("first"));
		});

		it("forgets the way forward once another commit is selected", async () => {
			await reader.go("back");
			await reader.select("fourth");

			await reader.go("forward");

			expect(reader.on).toEqual(placeOn("fourth"));
		});

		it("closes a file opened since before it leaves the commit", async () => {
			await reader.openFile("second");
			await reader.go("back");
			const once = { ...reader.on, reads: reader.reads("second") };

			await reader.go("back");

			expect(once).toEqual({ ...placeOn("second"), reads: false });
			expect(reader.on).toEqual(placeOn("first"));
		});
	});

	describe("the details of a commit scrolled down to its parent's link", () => {
		beforeEach(async () => {
			await reader.select("first");
			await fireEvent.scroll(reader.details, { target: { scrollTop: 90 } });
			await reader.followParent("second");
		});

		it("start at the top for the parent", () => {
			expect(reader.details.scrollTop).toBe(0);
		});

		it("are found scrolled there on the way back", async () => {
			await reader.go("back");

			expect(reader.details.scrollTop).toBe(90);
		});
	});

	it("returns to the file that was open when a parent's link was followed", async () => {
		await reader.select("first");
		await reader.openFile("first");
		await reader.followParent("second");

		await reader.go("back");

		expect(reader.on).toEqual(placeOn("first"));
		expect(reader.reads("first")).toBe(true);
	});

	it("returns to the uncommitted changes from a branch", async () => {
		reader.host.seedUncommittedChanges();
		await reader.pressBranch();

		await reader.go("back");

		expect(reader.on.details).toBeNull();
	});

	it("finds the graph scrolled where it was when a branch was pressed", async () => {
		await reader.select("fourth");
		reader.graph.scrollTop = 37;
		await reader.pressBranch();
		reader.graph.scrollTop = 0;

		await reader.go("back");

		expect(reader.on).toEqual(placeOn("fourth"));
		expect(reader.graph.scrollTop).toBe(37);
	});

	it("stays where it is on back once a branch is pressed for the commit on show", async () => {
		await reader.select("first");
		await reader.pressBranch();

		await reader.go("back");

		expect(reader.on).toEqual(placeOn("first"));
	});

	it("returns in one step from a search to the commit it started on", async () => {
		await reader.select("fourth");
		await reader.search("second", "first");
		await press("Next match");
		const found = reader.on;

		await reader.go("back");

		expect(found).toEqual(placeOn("first"));
		expect(reader.on).toEqual(placeOn("fourth"));
	});

	describe("going back from a file open over the graph", () => {
		beforeEach(async () => {
			await reader.select("first");
			await reader.openFile("first");
		});

		it("shows the graph with the commit still selected", async () => {
			await reader.go("back");

			expect(reader.reads("first")).toBe(false);
			expect(reader.on).toEqual(placeOn("first"));
		});

		it("opens the file again on forward", async () => {
			await reader.go("back");

			await reader.go("forward");

			expect(reader.reads("first")).toBe(true);
		});

		it("does nothing more once Escape closed the file", async () => {
			await pressKey("Escape");

			await reader.go("back");

			expect(reader.on).toEqual(placeOn("first"));
		});
	});

	describe("going back from a comparison", () => {
		beforeEach(async () => {
			await reader.select("first");
			await reader.compareWith("third");
		});

		it("shows the commit it was made from", async () => {
			await reader.go("back");

			expect(screen.queryByTestId("compare-header")).not.toBeInTheDocument();
			expect(reader.on.details).toBe("first");
		});

		it("shows the comparison again on forward", async () => {
			await reader.go("back");

			await reader.go("forward");

			expect(screen.getByTestId("compare-header")).toBeVisible();
		});
	});

	describe("going back from the review the toolbar opened", () => {
		it("shows the file it was opened over", async () => {
			await reader.select("first");
			await reader.openFile("first");
			await reader.setReviewing(true);
			const readsUnderReview = reader.reads("first");

			await reader.go("back");

			expect(readsUnderReview).toBe(false);
			expect(reader.reads("first")).toBe(true);
		});

		it("leaves the links followed before it to go back through", async () => {
			await reader.select("first");
			await reader.followParent("second");
			await reader.setReviewing(true);
			await reader.setReviewing(false);

			await reader.go("back");

			expect(reader.on).toEqual(placeOn("first"));
		});
	});
});

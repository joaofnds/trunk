import { fireEvent, render, screen } from "@testing-library/svelte";

import { describe, expect, it } from "vitest";

import { loseDelta } from "../../__tests__/helpers/lost-mac.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	bandDot,
	bandLines,
	bandRegion,
	controlAfterTheBand,
	endCommit,
	showBand,
} from "../../__tests__/helpers/tabs/shown-machine-band.js";
import MachineBand from "./MachineBand.svelte";

describe(MachineBand, () => {
	it("says nothing of a repository on this machine", () => {
		render(MachineBand, { props: { repoPath: "/home/me/atlas" } });

		expect(screen.queryByRole("region")).toBeNull();
	});

	it("says nothing while delta is connected", () => {
		showBand();

		expect(screen.getByRole("status")).toHaveTextContent("");
		expect(screen.queryByRole("button")).toBeNull();
	});

	describe("while delta may answer a later try", () => {
		it("says it is not connected, why, and that Trunk tries again by itself", () => {
			const { connections } = showBand();

			loseDelta(connections);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Not connected to delta.",
			);
			expect(bandRegion()).toHaveTextContent(
				"It could not be reached. Trunk tries again by itself.",
			);
			expect(bandDot()).toHaveClass("bg-warning");
		});

		it("says Trunk tries again by itself when it heard no reason", () => {
			const { connections } = showBand();

			loseDelta(connections, { reason: null });

			expect(bandRegion()?.querySelector("p")).toHaveTextContent(
				/^Trunk tries again by itself\.$/,
			);
		});

		it("tries delta at once when Retry is pressed", async () => {
			const { tries, connections } = showBand();
			loseDelta(connections);

			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(tries).toEqual(["delta"]);
		});
	});

	it("says delta needs a change first when no later try alone mends it", () => {
		const { connections } = showBand();

		loseDelta(connections, {
			reason: "Trunk's background service there stopped",
			needsAChange: true,
		});

		expect(bandRegion()).toHaveTextContent(
			"Trunk's background service there stopped. Trunk keeps trying, but this needs a change on delta or in Tailscale first.",
		);
		expect(bandDot()).toHaveClass("bg-danger");
		expect(screen.getByRole("button", { name: "Retry" })).toBeVisible();
	});

	describe("while a try asked for is under way", () => {
		it("says it is connecting, over why the last try failed", async () => {
			const { connections } = showBand();
			loseDelta(connections);

			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(screen.getByRole("status")).toHaveTextContent(
				"Connecting to delta…",
			);
			expect(bandDot()).toHaveClass("text-accent");
			expect(bandDot()?.querySelector("svg")).toHaveClass("animate-spin");
			expect(bandRegion()).toHaveTextContent(
				"It could not be reached. Trunk tries again by itself.",
			);
		});

		it("holds Retry busy where it was, so the keys stay on it", async () => {
			const { connections } = showBand();
			loseDelta(connections);
			const retry = screen.getByRole("button", { name: "Retry" });
			retry.focus();

			await fireEvent.click(retry);

			expect(retry).toHaveAttribute("aria-busy", "true");
			expect(retry).toHaveFocus();
		});
	});

	it("says nothing of a try Trunk makes by itself", async () => {
		const { scheduler, tries, connections } = showBand();
		loseDelta(connections);

		scheduler.advanceBy(1000);
		await repliesShown();

		expect(tries).toEqual(["delta"]);
		expect(screen.getByRole("status")).toHaveTextContent(
			"Not connected to delta.",
		);
		expect(screen.getByRole("button", { name: "Retry" })).not.toHaveAttribute(
			"aria-busy",
		);
	});

	describe("when a commit's connection ended before it was answered", () => {
		it("says the commit may have been made and Trunk will not send it again, while delta is not connected", () => {
			const { connections } = showBand();
			loseDelta(connections);

			endCommit(connections);

			expect(screen.getByRole("status")).toHaveTextContent(
				"The connection to delta ended before your commit was confirmed.",
			);
			expect(bandLines()).toEqual([
				"It could not be reached.",
				"It may or may not have been made. The history shows which once delta answers; Trunk will not send it again by itself.",
			]);
			expect(bandDot()).toHaveClass("bg-warning");
			expect(screen.getByRole("button", { name: "Retry" })).toBeVisible();
		});

		it("marks the note red, and says why, while delta needs a change first", () => {
			const { connections } = showBand();
			loseDelta(connections, {
				reason: "Trunk's background service there stopped",
				needsAChange: true,
			});

			endCommit(connections);

			expect(bandDot()).toHaveClass("bg-danger");
			expect(bandLines()[0]).toBe("Trunk's background service there stopped.");
		});

		it("says delta is connecting, under the note, while a try asked for runs", async () => {
			const { connections } = showBand();
			loseDelta(connections);
			endCommit(connections);

			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(screen.getByRole("status")).toHaveTextContent(
				"The connection to delta ended before your commit was confirmed.",
			);
			expect(bandLines()[0]).toBe("Connecting to delta…");
			expect(bandDot()?.querySelector("svg")).toHaveClass("animate-spin");
		});

		it("says the history now shows whether it was made, and offers Dismiss, once delta is connected", () => {
			const { connections } = showBand();

			endCommit(connections);

			expect(screen.getByRole("status")).toHaveTextContent(
				"The connection to delta ended before your commit was confirmed.",
			);
			expect(bandLines()).toEqual([
				"It may or may not have been made. The history shows which; Trunk did not send it again.",
			]);
			expect(bandDot()).toHaveClass("bg-warning");
			expect(screen.getByRole("button", { name: "Dismiss" })).toBeVisible();
		});

		it("hands the keys to the control after the band when Dismiss had them", async () => {
			const { connections } = showBand();
			const history = controlAfterTheBand("History");
			endCommit(connections);
			const dismiss = screen.getByRole("button", { name: "Dismiss" });
			dismiss.focus();

			await fireEvent.click(dismiss);

			expect(history).toHaveFocus();
		});

		it("leaves the keys where they were when Dismiss did not have them", async () => {
			const { connections } = showBand();
			controlAfterTheBand("History");
			const elsewhere = controlAfterTheBand("Elsewhere");
			endCommit(connections);
			elsewhere.focus();

			await fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));

			expect(elsewhere).toHaveFocus();
		});

		it("says nothing once dismissed", async () => {
			const { connections } = showBand();
			endCommit(connections);

			await fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));

			expect(screen.getByRole("status")).toHaveTextContent("");
			expect(screen.queryByRole("button")).toBeNull();
		});

		it("says nothing of a commit to another repository on delta", () => {
			const { connections } = showBand();

			endCommit(connections, "tailnet://delta/home/me/beacon");

			expect(screen.getByRole("status")).toHaveTextContent("");
		});
	});
});

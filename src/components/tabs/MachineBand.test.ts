import { fireEvent, render, screen } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { describe, expect, it, onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import {
	COMMIT,
	reportWriteFailure,
} from "../../lib/machines/unconfirmed-writes.svelte.js";
import MachineBand from "./MachineBand.svelte";

const ON_DELTA = "tailnet://delta/home/me/atlas";

/** The band of a repository at `repoPath`, in a window whose every try at
 *  reaching a machine never ends. */
function band(repoPath = ON_DELTA) {
	const scheduler = new FakeScheduler();
	const tries: string[] = [];
	const connections = new MachineConnections(scheduler, (machine) => {
		tries.push(machine);
		return new Promise(() => {});
	});
	render(MachineBand, {
		props: { repoPath },
		context: new Map<symbol, unknown>([[MACHINE_CONNECTIONS, connections]]),
	});
	function loseDelta(reason: string | null, needsAChange = false) {
		connections.heard({
			machine: "delta",
			connected: false,
			reason,
			needs_a_change: needsAChange,
		});
		flushSync();
	}

	function commitEnded(onRepository = repoPath) {
		reportWriteFailure(connections.unconfirmed, {
			repoPath: onRepository,
			write: COMMIT,
			rejection: {
				code: "connection_ended",
				message: "The connection to delta ended before it answered.",
			},
			fallback: "Commit failed",
		});
		flushSync();
	}

	return { scheduler, tries, loseDelta, commitEnded };
}

/** A button placed after the band in the document, as the repository pane's
 *  controls are in the window. */
function controlAfterTheBand(name: string): HTMLButtonElement {
	const control = document.createElement("button");
	control.textContent = name;
	document.body.append(control);
	onTestFinished(() => control.remove());

	return control;
}

function region(): HTMLElement | null {
	return screen.queryByRole("region", { name: "Connection to delta" });
}

function dot(): Element | null | undefined {
	return region()?.querySelector('[aria-hidden="true"]');
}

function lines(): string[] {
	return Array.from(region()?.querySelectorAll("p") ?? []).map(
		(line) => line.textContent ?? "",
	);
}

describe("MachineBand", () => {
	it("says nothing of a repository on this machine", () => {
		render(MachineBand, { props: { repoPath: "/home/me/atlas" } });

		expect(screen.queryByRole("region")).toBeNull();
	});

	it("says nothing while delta is connected", () => {
		band();

		expect(screen.getByRole("status")).toHaveTextContent("");
		expect(screen.queryByRole("button")).toBeNull();
	});

	describe("while delta may answer a later try", () => {
		it("says it is not connected, why, and that Trunk tries again by itself", () => {
			const { loseDelta } = band();

			loseDelta("it could not be reached");

			expect(screen.getByRole("status")).toHaveTextContent(
				"Not connected to delta.",
			);
			expect(region()).toHaveTextContent(
				"It could not be reached. Trunk tries again by itself.",
			);
			expect(dot()).toHaveClass("bg-warning");
		});

		it("says Trunk tries again by itself when it heard no reason", () => {
			const { loseDelta } = band();

			loseDelta(null);

			expect(region()?.querySelector("p")).toHaveTextContent(
				/^Trunk tries again by itself\.$/,
			);
		});

		it("tries delta at once when Retry is pressed", async () => {
			const { tries, loseDelta } = band();
			loseDelta("it could not be reached");

			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(tries).toEqual(["delta"]);
		});
	});

	it("says delta needs a change first when no later try alone mends it", () => {
		const { loseDelta } = band();

		loseDelta("Trunk's background service there stopped", true);

		expect(region()).toHaveTextContent(
			"Trunk's background service there stopped. Trunk keeps trying, but this needs a change on delta or in Tailscale first.",
		);
		expect(dot()).toHaveClass("bg-danger");
		expect(screen.getByRole("button", { name: "Retry" })).toBeVisible();
	});

	describe("while a try asked for is under way", () => {
		it("says it is connecting, over why the last try failed", async () => {
			const { loseDelta } = band();
			loseDelta("it could not be reached");

			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(screen.getByRole("status")).toHaveTextContent(
				"Connecting to delta…",
			);
			expect(dot()).toHaveClass("text-accent");
			expect(dot()?.querySelector("svg")).toHaveClass("animate-spin");
			expect(region()).toHaveTextContent(
				"It could not be reached. Trunk tries again by itself.",
			);
		});

		it("holds Retry busy where it was, so the keys stay on it", async () => {
			const { loseDelta } = band();
			loseDelta("it could not be reached");
			const retry = screen.getByRole("button", { name: "Retry" });
			retry.focus();

			await fireEvent.click(retry);

			expect(retry).toHaveAttribute("aria-busy", "true");
			expect(retry).toHaveFocus();
		});
	});

	it("says nothing of a try Trunk makes by itself", async () => {
		const { scheduler, tries, loseDelta } = band();
		loseDelta("it could not be reached");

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
			const { loseDelta, commitEnded } = band();
			loseDelta("it could not be reached");

			commitEnded();

			expect(screen.getByRole("status")).toHaveTextContent(
				"The connection to delta ended before your commit was confirmed.",
			);
			expect(lines()).toEqual([
				"It could not be reached.",
				"It may or may not have been made. The history shows which once delta answers; Trunk will not send it again by itself.",
			]);
			expect(dot()).toHaveClass("bg-warning");
			expect(screen.getByRole("button", { name: "Retry" })).toBeVisible();
		});

		it("marks the note red, and says why, while delta needs a change first", () => {
			const { loseDelta, commitEnded } = band();
			loseDelta("Trunk's background service there stopped", true);

			commitEnded();

			expect(dot()).toHaveClass("bg-danger");
			expect(lines()[0]).toBe("Trunk's background service there stopped.");
		});

		it("says delta is connecting, under the note, while a try asked for runs", async () => {
			const { loseDelta, commitEnded } = band();
			loseDelta("it could not be reached");
			commitEnded();

			await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

			expect(screen.getByRole("status")).toHaveTextContent(
				"The connection to delta ended before your commit was confirmed.",
			);
			expect(lines()[0]).toBe("Connecting to delta…");
			expect(dot()?.querySelector("svg")).toHaveClass("animate-spin");
		});

		it("says the history now shows whether it was made, and offers Dismiss, once delta is connected", () => {
			const { commitEnded } = band();

			commitEnded();

			expect(screen.getByRole("status")).toHaveTextContent(
				"The connection to delta ended before your commit was confirmed.",
			);
			expect(lines()).toEqual([
				"It may or may not have been made. The history shows which; Trunk did not send it again.",
			]);
			expect(dot()).toHaveClass("bg-warning");
			expect(screen.getByRole("button", { name: "Dismiss" })).toBeVisible();
		});

		it("hands the keys to the control after the band when Dismiss had them", async () => {
			const { commitEnded } = band();
			const history = controlAfterTheBand("History");
			commitEnded();
			const dismiss = screen.getByRole("button", { name: "Dismiss" });
			dismiss.focus();

			await fireEvent.click(dismiss);

			expect(history).toHaveFocus();
		});

		it("leaves the keys where they were when Dismiss did not have them", async () => {
			const { commitEnded } = band();
			controlAfterTheBand("History");
			const elsewhere = controlAfterTheBand("Elsewhere");
			commitEnded();
			elsewhere.focus();

			await fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));

			expect(elsewhere).toHaveFocus();
		});

		it("says nothing once dismissed", async () => {
			const { commitEnded } = band();
			commitEnded();

			await fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));

			expect(screen.getByRole("status")).toHaveTextContent("");
			expect(screen.queryByRole("button")).toBeNull();
		});

		it("says nothing of a commit to another repository on delta", () => {
			const { commitEnded } = band();

			commitEnded("tailnet://delta/home/me/beacon");

			expect(screen.getByRole("status")).toHaveTextContent("");
		});
	});
});

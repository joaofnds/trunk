import { render, screen } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import CommitDetailLoading from "./CommitDetailLoading.svelte";

/** A commit whose place in the graph is not known. */
const pending = {
	oid: "abc123def4567890",
	onclose: () => {},
	pager: null,
	onnavigate: () => {},
	pagerKeys: true,
	awaiting: null,
};

describe("CommitDetailLoading", () => {
	it("names the commit it is loading by its short id", () => {
		render(CommitDetailLoading, {
			props: pending,
		});

		expect(screen.getByRole("status")).toHaveTextContent(
			"Loading commit abc123d…",
		);
	});

	describe("while its machine cannot be reached", () => {
		/** The pending detail of a commit whose read waits on delta, which the
		 *  window last heard could not be reached for the reason given. */
		function awaitingDelta(needsAChange: boolean) {
			const connections = new MachineConnections(
				new FakeScheduler(),
				async () => {},
			);
			connections.heard({
				machine: "delta",
				connected: false,
				reason: "it could not be reached",
				needs_a_change: needsAChange,
			});
			render(CommitDetailLoading, {
				props: { ...pending, awaiting: "delta" },
				context: new Map<symbol, unknown>([[MACHINE_CONNECTIONS, connections]]),
			});
			flushSync();
		}

		function mark(): Element | null {
			return screen.getByRole("status").querySelector('[aria-hidden="true"]');
		}

		it("marks the sentence as the band marks a machine Trunk tries again by itself", () => {
			awaitingDelta(false);

			expect(screen.getByRole("status")).toHaveTextContent(
				"Commit abc123d opens once delta answers.",
			);
			expect(mark()).toHaveClass("bg-warning");
		});

		it("marks the sentence as the band marks a machine that needs a change first", () => {
			awaitingDelta(true);

			expect(mark()).toHaveClass("bg-danger");
		});
	});

	it("draws no mark while it is loading", () => {
		render(CommitDetailLoading, {
			props: pending,
		});

		expect(
			screen.getByRole("status").querySelector('[aria-hidden="true"]'),
		).toBeNull();
	});
});

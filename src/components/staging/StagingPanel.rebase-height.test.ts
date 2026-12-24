import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { StagingHost } from "../../__tests__/helpers/staging-host.js";
import type { OperationType } from "../../lib/command-replies.js";
import StagingPanel from "./StagingPanel.svelte";

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
});

describe(StagingPanel, () => {
	describe("resizing the rebase form", () => {
		beforeEach(async () => {
			host.stops({ op_type: "Rebase", progress: "2/5" });
			await host.open();
		});

		function theHandle(): HTMLElement {
			return screen.getByRole("slider", { name: "Resize rebase form" });
		}

		function formHeight(): string {
			return screen.getByTestId("rebase-footer").style.height;
		}

		/** Presses `key` often enough to reach either limit. */
		async function hold(key: string): Promise<void> {
			for (let count = 0; count < 41; count++) {
				await fireEvent.keyDown(theHandle(), { key });
			}
		}

		async function drag(from: number, to: number): Promise<void> {
			await fireEvent.mouseDown(theHandle(), { clientY: from });
			await fireEvent.mouseMove(window, { clientY: to });
			await fireEvent.mouseUp(window);
		}

		it("grows by a step at ArrowUp", async () => {
			await fireEvent.keyDown(theHandle(), { key: "ArrowUp" });

			expect(formHeight()).toBe("228px");
			expect(theHandle()).toHaveAttribute("aria-valuenow", "228");
		});

		it("shrinks by a step at ArrowDown", async () => {
			await fireEvent.keyDown(theHandle(), { key: "ArrowDown" });

			expect(formHeight()).toBe("212px");
		});

		it("follows a drag of the handle", async () => {
			await drag(400, 360);

			expect(formHeight()).toBe("260px");
		});

		it.each([
			{ key: "ArrowUp", limit: "tallest", height: "500px" },
			{ key: "ArrowDown", limit: "shortest", height: "168px" },
		])("stops $key at the $limit height", async ({ key, height }) => {
			await hold(key);

			expect(formHeight()).toBe(height);
		});

		it.each([
			{ limit: "tallest", to: 0, height: "500px" },
			{ limit: "shortest", to: 800, height: "168px" },
		])("stops a drag at the $limit height", async ({ to, height }) => {
			await drag(400, to);

			expect(formHeight()).toBe(height);
		});
	});

	it.each<{ state: string; operation: OperationType }>([
		{ state: "nothing is in progress", operation: "None" },
		{ state: "a merge is stopped", operation: "Merge" },
	])(
		"draws the line above the form as no control while $state",
		async ({ operation }) => {
			host.stops({ op_type: operation });

			const { container } = await host.open();

			expect(screen.queryByRole("slider")).toBeNull();
			expect(container.querySelectorAll(".splitter-bar")).toHaveLength(1);
		},
	);
});

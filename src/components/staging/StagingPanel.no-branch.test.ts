import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeFile } from "../../__tests__/helpers/factories.js";
import { aMerge } from "../../__tests__/helpers/operations.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { StagingHost } from "../../__tests__/helpers/staging/staging-host.js";
import StagingPanel from "./StagingPanel.svelte";

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
	host.holds({ unstaged: [makeFile("README.md")] });
});

describe(StagingPanel, () => {
	describe("while HEAD is detached", () => {
		it("says the changes are on no branch", async () => {
			await host.open({ detached: true });

			expect(screen.getByRole("button", { name: "no branch" })).toBeVisible();
		});

		it("creates a branch where HEAD is", async () => {
			host.accepts("create_branch");
			await host.open({ detached: true });

			await press("no branch");
			await fireEvent.input(screen.getByLabelText(/^Branch name/), {
				target: { value: "fresh" },
			});
			await press("Create Branch");

			expect(host.sent("create_branch")).toEqual([
				{
					path: "/repo",
					name: "fresh",
					fromOid: null,
					editsInTheWay: "refuse",
				},
			]);
		});

		it("leaves it to an operation's banner to say where HEAD is", async () => {
			host.stops(aMerge());

			await host.open({ detached: true });

			expect(screen.queryByRole("button", { name: "no branch" })).toBeNull();
		});

		it("says nothing until it knows whether an operation is under way", async () => {
			const operation = host.holdNextReply("get_operation_state");

			await host.open({ detached: true });
			await operation.entered;

			expect(screen.queryByRole("button", { name: "no branch" })).toBeNull();
		});
	});

	it("says nothing of the kind on a branch", async () => {
		await host.open({ currentBranch: "main" });

		expect(screen.queryByRole("button", { name: "no branch" })).toBeNull();
	});
});

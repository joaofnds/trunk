import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import BranchChip from "./BranchChip.svelte";

describe("BranchChip", () => {
	let host: RepositoryReadHost;
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("copies the branch name when pressed", async () => {
		render(BranchChip, { props: { name: "feature/login" } });

		await fireEvent.click(
			screen.getByRole("button", { name: "feature/login" }),
		);

		expect(host.clipboard.text).toBe("feature/login");
	});

	it("draws the branch as a ref chip", () => {
		render(BranchChip, { props: { name: "feature/login" } });

		expect(screen.getByRole("button", { name: "feature/login" })).toHaveClass(
			"rounded-full",
			"bg-chip-accent-bg",
			"font-mono",
		);
	});

	it("marks a branch with the branch glyph", () => {
		const { container } = render(BranchChip, { props: { name: "main" } });

		expect(container.querySelector(".lucide-git-branch")).not.toBeNull();
	});

	it("marks a lane-toned branch with the graph's local-branch glyph", () => {
		const { container } = render(BranchChip, {
			props: { name: "main", tone: "lane" },
		});

		expect(container.querySelector(".lucide-laptop")).not.toBeNull();
		expect(container.querySelector(".lucide-git-branch")).toBeNull();
	});

	it("lets a name too long for its row end in an ellipsis", () => {
		render(BranchChip, { props: { name: "feature/login" } });

		expect(screen.getByRole("button")).toHaveClass("chip-truncate");
	});
});

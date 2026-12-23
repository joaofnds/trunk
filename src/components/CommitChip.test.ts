import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import CommitChip from "./CommitChip.svelte";

const OID = "7d6008b2c4e1f0a9b8c7d6e5f4a3b2c1d0e9f8a7";

describe("CommitChip", () => {
	let host: RepositoryReadHost;
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("copies the full SHA when pressed", async () => {
		render(CommitChip, { props: { oid: OID } });

		await fireEvent.click(screen.getByRole("button", { name: "7d6008b" }));

		expect(host.clipboard.text).toBe(OID);
	});

	it("draws the commit as a ref chip", () => {
		render(CommitChip, { props: { oid: OID } });

		expect(screen.getByRole("button", { name: "7d6008b" })).toHaveClass(
			"rounded-full",
			"bg-chip-accent-bg",
			"font-mono",
		);
	});
});

import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { makeBranch } from "../../__tests__/helpers/factories.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { Sidebar } from "../../__tests__/helpers/sidebar/sidebar.js";
import { stubVirtualListLayout } from "../../__tests__/helpers/virtual-list-layout.js";
import BranchSidebar from "./BranchSidebar.svelte";

const OID = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
const ROW = "Detached at a1b2c3d";
const refs = { detached_head: OID, local: [makeBranch("main")] };

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	stubVirtualListLayout();
});

describe(BranchSidebar, () => {
	describe("while HEAD is detached", () => {
		it("leads the local branches with the commit HEAD is on, and leaves it out of their count", async () => {
			Sidebar.show(host, { refs });

			await screen.findByRole("button", { name: "Local (1)" });
			const rows = within(
				screen.getByTestId("branch-section-local"),
			).getAllByTestId("branch-row");

			expect(rows.map((row) => row.textContent?.trim())).toEqual([
				expect.stringMatching(/^Detached at a1b2c3d\s*HEAD$/),
				"main",
			]);
		});

		it("says so in a repository with no local branch", async () => {
			Sidebar.show(host, { refs: { detached_head: OID } });

			expect(await screen.findByText(ROW)).toBeInTheDocument();
		});

		it("goes to that commit", async () => {
			const navigated: string[] = [];
			Sidebar.show(host, {
				refs,
				props: { onrefnavigate: (ref) => navigated.push(ref) },
			});

			await fireEvent.click(await screen.findByText(ROW));

			expect(navigated).toEqual([OID]);
		});

		it("starts a branch there from its menu", async () => {
			const sidebar = Sidebar.show(host, { refs });

			await sidebar.choose("Create Branch…", ROW);

			expect(sidebar.newBranchName()).toBeVisible();
		});

		it("copies that commit's whole SHA from its menu", async () => {
			const sidebar = Sidebar.show(host, { refs });

			await sidebar.choose("Copy SHA", ROW);

			expect(host.clipboard.text).toBe(OID);
		});

		it("leaves the row out of a filtered list", async () => {
			const sidebar = Sidebar.show(host, { refs });
			await screen.findByText(ROW);

			await sidebar.search("main");

			expect(
				screen.getByRole("button", { name: "Local (1 of 1)" }),
			).toBeInTheDocument();
			expect(screen.queryByText(ROW)).toBeNull();
		});
	});

	it("names no commit while HEAD is on a branch", async () => {
		Sidebar.show(host, {
			refs: { local: [makeBranch("main", { is_head: true })] },
		});

		await screen.findByText("main");

		expect(screen.queryByText(/^Detached at/)).toBeNull();
	});
});

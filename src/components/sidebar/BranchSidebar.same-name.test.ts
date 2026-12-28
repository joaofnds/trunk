import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	makeBranch,
	makeRemoteBranch,
} from "../../__tests__/helpers/factories.js";
import { aBranchName } from "../../__tests__/helpers/git-names.js";
import { graphOf } from "../../__tests__/helpers/graph-commits.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { Sidebar } from "../../__tests__/helpers/sidebar/sidebar.js";
import type { RebasePreviewTarget } from "../../lib/command-arguments.js";
import BranchSidebar from "./BranchSidebar.svelte";

const SLASHLESS = "refs/remotes/standalone";
const GROUPED = "refs/remotes/unknown/standalone";

describe(BranchSidebar, () => {
	describe("with two remote branches drawn under one name", () => {
		let host: RepositoryReadHost;
		let sidebar: Sidebar;
		let navigated: string[];
		let previews: RebasePreviewTarget[];

		beforeEach(async () => {
			host = RepositoryReadHost.untilTestEnds();
			host.seedResponse("checkout_remote_branch", aBranchName("standalone"));
			host.seedResponse("set_ref_visibility", graphOf([]));
			navigated = [];
			previews = [];
			sidebar = Sidebar.show(host, {
				refs: {
					local: [makeBranch("main", { is_head: true })],
					remote: [
						makeRemoteBranch(null, "standalone"),
						makeRemoteBranch("unknown", "standalone"),
					],
				},
				props: {
					onrefnavigate: (ref) => navigated.push(ref),
					onopenrebaseeditor: (target) => previews.push(target),
				},
			});
			await sidebar.pressSection("Remote (2)");
		});

		it("goes to the one pressed", async () => {
			const [first, second] = sidebar.rows("standalone");

			await fireEvent.click(first);
			await fireEvent.click(second);

			expect(navigated).toEqual([SLASHLESS, GROUPED]);
		});

		it("checks out the one double-clicked", async () => {
			const [row] = sidebar.rows("standalone");

			await fireEvent.dblClick(row);
			await repliesShown();

			expect(host.sent("checkout_remote_branch")).toEqual([
				{ path: "/test/repo", remoteRef: SLASHLESS, editsInTheWay: "refuse" },
			]);
		});

		it("marks only the one it is checking out", async () => {
			const checkout = host.holdNextReply("checkout_remote_branch");
			const [first, second] = sidebar.rows("standalone");

			await fireEvent.dblClick(second);
			await checkout.entered;

			expect(first).toHaveAttribute("aria-busy", "false");
			expect(second).toHaveAttribute("aria-busy", "true");
			checkout.release(aBranchName("standalone"));
		});

		it("plans the rebase onto the one whose menu asks for it", async () => {
			const [row] = sidebar.rows("standalone");
			await sidebar.menuOf(row);

			host.contextMenu.choose("Interactive Rebase standalone…");

			expect(previews).toEqual([{ kind: "branch", refName: SLASHLESS }]);
		});

		it.each([
			["row", "Hide standalone"],
			["remote", "Hide all unknown branches"],
		])("hides each from the eye of its own %s", async (_level, label) => {
			const [first, second] = screen.getAllByLabelText(label);
			await fireEvent.click(first);
			await repliesShown();

			await fireEvent.click(second);
			await repliesShown();

			expect(
				host.sent("set_ref_visibility").map(({ visibility }) => visibility),
			).toEqual([
				{ hiddenRefs: [SLASHLESS], hiddenStashes: [] },
				{ hiddenRefs: [SLASHLESS, GROUPED], hiddenStashes: [] },
			]);
		});

		it("hides both from the eye of the Remote section", async () => {
			await sidebar.press("Hide all Remote refs");
			await repliesShown();

			expect(
				host.sent("set_ref_visibility").map(({ visibility }) => visibility),
			).toEqual([{ hiddenRefs: [SLASHLESS, GROUPED], hiddenStashes: [] }]);
		});
	});
});

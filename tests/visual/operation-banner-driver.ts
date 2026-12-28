import type { Locator } from "playwright";
import type { RepoSpec, SpecStep } from "../app/harness/host-client.js";
import { extentOf, isCutShort } from "./measure-element.js";
import type { Scene } from "./scene.js";

interface Sides {
	/** The branch checked out. */
	readonly on: string;
	readonly other: string;
}

export function stoppedMerge(sides: Sides): Scene<OperationBannerDriver> {
	return async (app, signal) => {
		const path = await app.openRepository(conflicting(sides), signal);
		await app.invoke("merge_branch_begin", { path, branch: sides.other });

		return OperationBannerDriver.shown(
			app.page.getByTestId("operation-banner"),
			signal,
		);
	};
}

export function stoppedRebase(sides: Sides): Scene<OperationBannerDriver> {
	return async (app, signal) => {
		const path = await app.openRepository(conflicting(sides), signal);
		await app.invoke("rebase_branch", { path, ontoBranch: sides.other });

		return OperationBannerDriver.shown(
			app.page.getByTestId("operation-banner"),
			signal,
		);
	};
}

function conflicting({ on, other }: Sides): RepoSpec {
	return {
		steps: [
			...committing("base"),
			{ step: "branch", name: on },
			{ step: "branch", name: other },
			{ step: "checkout", name: other },
			...committing("theirs"),
			{ step: "checkout", name: on },
			...committing("ours"),
		],
	};
}

function committing(content: string): SpecStep[] {
	return [
		{ step: "file", path: "shared.txt", content },
		{ step: "commit", message: content },
	];
}

class OperationBannerDriver {
	private constructor(private readonly sides: Locator) {}

	static async shown(
		sides: Locator,
		signal: AbortSignal,
	): Promise<OperationBannerDriver> {
		await sides.waitFor({ signal });

		return new OperationBannerDriver(sides);
	}

	isBranchCut(branch: string): Promise<boolean> {
		return isCutShort(this.name(branch));
	}

	async sharesLine(first: string, second: string): Promise<boolean> {
		const one = await extentOf(this.name(first));
		const other = await extentOf(this.name(second));

		return one.top < other.bottom && other.top < one.bottom;
	}

	private name(branch: string): Locator {
		return this.sides.getByText(branch, { exact: true });
	}
}

import type { Locator } from "playwright";
import type { RepoSpec, SpecStep } from "../app/harness/host-client.js";
import { extentOf, isCutShort, wholenessOf } from "./measure-element.js";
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

export function stoppedCherryPick(
	summary: string,
): Scene<OperationBannerDriver> {
	return async (app, signal) => {
		const other = "other";
		const path = await app.openRepository(
			conflicting({ on: "current", other }, summary),
			signal,
		);
		const oid = await app.invoke("resolve_ref", { path, refName: other });
		await app.invoke("cherry_pick", { path, oid });

		return OperationBannerDriver.shown(
			app.page.getByTestId("operation-banner"),
			signal,
		);
	};
}

function conflicting(
	{ on, other }: Sides,
	summaryOfOther = "theirs",
): RepoSpec {
	return {
		steps: [
			...committing("base"),
			{ step: "branch", name: on },
			{ step: "branch", name: other },
			{ step: "checkout", name: other },
			...committing(summaryOfOther),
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
	private constructor(private readonly banner: Locator) {}

	static async shown(
		banner: Locator,
		signal: AbortSignal,
	): Promise<OperationBannerDriver> {
		await banner.waitFor({ signal });

		return new OperationBannerDriver(banner);
	}

	isCut(words: string): Promise<boolean> {
		return isCutShort(this.name(words));
	}

	async clippedControls() {
		const controls = await wholenessOf(this.banner.getByRole("button"));

		return controls.filter(({ whole }) => !whole).map(({ name }) => name);
	}

	async sharesLine(first: string, second: string): Promise<boolean> {
		const one = await extentOf(this.name(first));
		const other = await extentOf(this.name(second));

		return one.top < other.bottom && other.top < one.bottom;
	}

	private name(words: string): Locator {
		return this.banner.getByText(words, { exact: true });
	}
}
